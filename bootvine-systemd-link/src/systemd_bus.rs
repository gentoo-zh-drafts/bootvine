use std::{
    fmt::{self, Display, Formatter},
    future::Future,
    io::ErrorKind,
    iter, mem,
    num::NonZeroUsize,
    pin::pin,
    time::Duration,
};

use bootvine_screen::boot_model::{Activity, BootProgress, JobKind, JobResult, Scope, UnitFacts};
use futures::{FutureExt, Stream, StreamExt, future::select};
use serde::{Deserialize, Serialize};
use tokio::{net::UnixStream, time::timeout};
use zbus::{
    Connection, DynamicType, MatchRule, Message, MessageStream, OwnedObjectPath, OwnedVariant,
    Type, connection::Builder as ConnectionBuilder, message::Type as MessageType,
    wire::DynamicDeserialize,
};

use crate::{
    descriptor_streams::{CarriedItem, unfold_carrying},
    failure_reason::FailureReason,
    link_error::LinkFailure,
    private_socket::SystemdPrivateSocket,
    systemd_names::{job_kind_from, job_result_from, systemd_unit_kind},
    unit_properties::{
        UnitKindProperties, UnitProperties, kind_interface, unit_facts_from, unit_id,
    },
};

const DESTINATION: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER_INTERFACE: &str = "org.freedesktop.systemd1.Manager";
const UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";
const JOB_INTERFACE: &str = "org.freedesktop.systemd1.Job";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const PRIVATE_SOCKET: &str = "/run/systemd/private";
const SIGNAL_QUEUE_CAPACITY: NonZeroUsize = NonZeroUsize::new(4096).expect("4096 is not zero");
const CALL_TIMEOUT: Duration = Duration::from_secs(1);

pub(crate) enum SignalBatch {
    Open(Vec<Signal>),
    Closed(Vec<Signal>),
}

pub(crate) enum Signal {
    JobNew {
        id: u32,
        job: OwnedObjectPath,
        unit: String,
    },
    JobRemoved {
        id: u32,
        unit: String,
        result: JobResult,
    },
    UnitChanged {
        path: OwnedObjectPath,
        activity: Activity,
    },
    BootFinished,
}

pub(crate) struct FetchedUnit {
    pub(crate) path: OwnedObjectPath,
    pub(crate) facts: UnitFacts,
    pub(crate) activity: Activity,
}

pub(crate) enum UnitLookup {
    Loaded(Box<FetchedUnit>),
    NotLoaded,
}

enum BusMessage {
    Signal(Signal),
    Unrelated,
}

pub(crate) struct JobListing {
    pub(crate) id: u32,
    pub(crate) unit: String,
    pub(crate) kind: JobKind,
}

#[derive(Deserialize, Type)]
struct ListedJob {
    id: u32,
    unit: String,
    kind: String,
    _job_state: String,
    _job_path: OwnedObjectPath,
    _unit_path: OwnedObjectPath,
}

impl From<ListedJob> for JobListing {
    fn from(listed_job: ListedJob) -> Self {
        Self {
            id: listed_job.id,
            unit: listed_job.unit,
            kind: job_kind_from(&listed_job.kind),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum StatusOutput {
    Silent,
    Configured,
}

impl StatusOutput {
    fn show_status_mode(self) -> &'static str {
        match self {
            Self::Silent => "no",
            Self::Configured => "",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum BusTransport {
    PrivateSocket,
    MessageBus,
}

impl Display for BusTransport {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::PrivateSocket => "the private socket",
            Self::MessageBus => "the bus",
        })
    }
}

#[derive(Clone, Copy)]
enum SignalStreamState {
    Open,
    Ended,
}

enum SignalArrival {
    Message(zbus::Result<Message>),
    StreamEnded,
}

impl From<Option<zbus::Result<Message>>> for SignalArrival {
    fn from(next_message: Option<zbus::Result<Message>>) -> Self {
        match next_message {
            Some(message) => Self::Message(message),
            None => Self::StreamEnded,
        }
    }
}

enum CallProgress<Answer> {
    Answered(Answer),
    SignalArrived(SignalArrival),
}

async fn private_socket_connection() -> Result<Connection, LinkFailure> {
    let stream = UnixStream::connect(PRIVATE_SOCKET)
        .await
        .map_err(LinkFailure::PrivateSocket)?;
    Ok(ConnectionBuilder::socket(SystemdPrivateSocket(stream))
        .p2p()
        .build()
        .await?)
}

pub(crate) struct BusConnection {
    connection: Connection,
    signal_stream: MessageStream,
    signal_stream_state: SignalStreamState,
    transport: BusTransport,
    early_signals: Vec<Signal>,
}

impl BusConnection {
    pub(crate) async fn open(scope: Scope) -> Result<Self, LinkFailure> {
        let (connection, transport) = match scope {
            Scope::System => match private_socket_connection().await {
                Err(LinkFailure::PrivateSocket(unavailable))
                    if matches!(
                        unavailable.kind(),
                        ErrorKind::NotFound
                            | ErrorKind::ConnectionRefused
                            | ErrorKind::PermissionDenied
                    ) =>
                {
                    (
                        ConnectionBuilder::system().build().await?,
                        BusTransport::MessageBus,
                    )
                }
                connected => (connected?, BusTransport::PrivateSocket),
            },
            Scope::User => (
                ConnectionBuilder::session().build().await?,
                BusTransport::MessageBus,
            ),
        };
        let signal_rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .path_namespace(MANAGER_PATH)
            .build()?;
        let signal_stream =
            MessageStream::for_match_rule(signal_rule, &connection, Some(SIGNAL_QUEUE_CAPACITY))
                .await?;
        Ok(Self {
            connection,
            signal_stream,
            signal_stream_state: SignalStreamState::Open,
            transport,
            early_signals: Vec::new(),
        })
    }

    #[must_use]
    pub(crate) fn transport(&self) -> BusTransport {
        self.transport
    }

    fn keep_arrived_signal(&mut self, signal_arrival: SignalArrival) -> Result<(), LinkFailure> {
        match signal_arrival {
            SignalArrival::Message(received) => {
                if let BusMessage::Signal(signal) = parse_signal(&received?) {
                    self.early_signals.push(signal);
                }
            }
            SignalArrival::StreamEnded => self.signal_stream_state = SignalStreamState::Ended,
        }
        Ok(())
    }

    async fn keeping_signals_until<Answer>(
        &mut self,
        answer: impl Future<Output = Answer>,
    ) -> Result<Answer, LinkFailure> {
        let mut answer = pin!(answer);
        loop {
            if let SignalStreamState::Ended = self.signal_stream_state {
                return Ok(answer.await);
            }
            let (call_progress, _) = select(
                answer.as_mut().map(CallProgress::Answered),
                self.signal_stream.next().map(|next_message| {
                    CallProgress::SignalArrived(SignalArrival::from(next_message))
                }),
            )
            .await
            .factor_first();
            match call_progress {
                CallProgress::Answered(call_answer) => return Ok(call_answer),
                CallProgress::SignalArrived(signal_arrival) => {
                    self.keep_arrived_signal(signal_arrival)?;
                }
            }
        }
    }

    async fn call<Arguments: Serialize + DynamicType>(
        &mut self,
        path: &str,
        interface: &str,
        member: &str,
        arguments: &Arguments,
    ) -> Result<Message, LinkFailure> {
        let connection = self.connection.clone();
        let pending_reply =
            connection.call_method(Some(DESTINATION), path, Some(interface), member, arguments);
        Ok(timeout(CALL_TIMEOUT, self.keeping_signals_until(pending_reply)).await???)
    }

    async fn manager_call<Arguments: Serialize + DynamicType>(
        &mut self,
        member: &str,
        arguments: &Arguments,
    ) -> Result<Message, LinkFailure> {
        self.call(MANAGER_PATH, MANAGER_INTERFACE, member, arguments)
            .await
    }

    async fn property(
        &mut self,
        path: &str,
        interface: &str,
        property: &str,
    ) -> Result<OwnedVariant, LinkFailure> {
        let property_reply = self
            .call(path, PROPERTIES_INTERFACE, "Get", &(interface, property))
            .await?;
        Ok(property_reply.body().deserialize()?)
    }

    pub(crate) async fn subscribe(&mut self) -> Result<(), LinkFailure> {
        self.manager_call("Subscribe", &()).await?;
        Ok(())
    }

    pub(crate) async fn change_status_output(
        &mut self,
        output: StatusOutput,
    ) -> Result<(), LinkFailure> {
        self.manager_call("SetShowStatus", &(output.show_status_mode(),))
            .await?;
        Ok(())
    }

    pub(crate) async fn default_target(&mut self) -> Result<String, LinkFailure> {
        let default_target_reply = self.manager_call("GetDefaultTarget", &()).await?;
        Ok(default_target_reply.body().deserialize()?)
    }

    pub(crate) async fn boot_progress(&mut self) -> Result<BootProgress, LinkFailure> {
        let finished = self
            .property(MANAGER_PATH, MANAGER_INTERFACE, "FinishTimestampMonotonic")
            .await?;
        Ok(match u64::try_from(finished)? {
            0 => BootProgress::InProgress,
            _ => BootProgress::Finished,
        })
    }

    pub(crate) async fn list_jobs(&mut self) -> Result<Vec<JobListing>, LinkFailure> {
        let job_list_reply = self.manager_call("ListJobs", &()).await?;
        let listed_jobs: Vec<ListedJob> = job_list_reply.body().deserialize()?;
        Ok(listed_jobs.into_iter().map(JobListing::from).collect())
    }

    pub(crate) async fn job_kind(&mut self, job: &OwnedObjectPath) -> Result<JobKind, LinkFailure> {
        let kind = match self.property(job.as_str(), JOB_INTERFACE, "JobType").await {
            Err(LinkFailure::UnknownObject) => {
                return Ok(JobKind::Unknown);
            }
            call_answer => call_answer?,
        };
        Ok(job_kind_from(&String::try_from(kind)?))
    }

    pub(crate) async fn fetch_unit(&mut self, name: &str) -> Result<UnitLookup, LinkFailure> {
        let path: OwnedObjectPath = match self.manager_call("GetUnit", &(name,)).await {
            Err(LinkFailure::NoSuchUnit) => {
                return Ok(UnitLookup::NotLoaded);
            }
            call_answer => call_answer?.body().deserialize()?,
        };
        self.lookup_at(name, path).await
    }

    pub(crate) async fn load_unit(&mut self, name: &str) -> Result<UnitLookup, LinkFailure> {
        let path: OwnedObjectPath = self
            .manager_call("LoadUnit", &(name,))
            .await?
            .body()
            .deserialize()?;
        self.lookup_at(name, path).await
    }

    async fn lookup_at(
        &mut self,
        name: &str,
        path: OwnedObjectPath,
    ) -> Result<UnitLookup, LinkFailure> {
        match self.unit_at(name, path).await {
            Err(LinkFailure::UnknownObject) => Ok(UnitLookup::NotLoaded),
            fetched => Ok(UnitLookup::Loaded(Box::new(fetched?))),
        }
    }

    async fn unit_at(
        &mut self,
        name: &str,
        path: OwnedObjectPath,
    ) -> Result<FetchedUnit, LinkFailure> {
        let properties: UnitProperties = self.all_properties(&path, UNIT_INTERFACE).await?;
        let kind_properties = match kind_interface(systemd_unit_kind(&unit_id(name, &properties))) {
            Some(interface) => self.all_properties(&path, interface).await?,
            None => UnitKindProperties::default(),
        };
        Ok(FetchedUnit {
            activity: Activity::from(&properties),
            facts: unit_facts_from(name, properties, &kind_properties),
            path,
        })
    }

    pub(crate) async fn failure_reason(
        &mut self,
        name: &str,
    ) -> Result<FailureReason, LinkFailure> {
        let Some(interface) = kind_interface(systemd_unit_kind(name)) else {
            return Ok(FailureReason::Unexplained);
        };
        let path: OwnedObjectPath = match self.manager_call("GetUnit", &(name,)).await {
            Err(LinkFailure::NoSuchUnit) => {
                return Ok(FailureReason::Unexplained);
            }
            call_answer => call_answer?.body().deserialize()?,
        };
        match self.all_properties(&path, interface).await {
            Err(LinkFailure::UnknownObject) => Ok(FailureReason::Unexplained),
            properties => Ok(FailureReason::from(&properties?)),
        }
    }

    async fn all_properties<Properties: for<'body> DynamicDeserialize<'body>>(
        &mut self,
        path: &OwnedObjectPath,
        interface: &str,
    ) -> Result<Properties, LinkFailure> {
        Ok(self
            .call(path.as_str(), PROPERTIES_INTERFACE, "GetAll", &(interface,))
            .await?
            .body()
            .deserialize()?)
    }

    pub(crate) async fn wait_for_signals(&mut self) -> Result<(), LinkFailure> {
        if self.early_signals.is_empty()
            && let SignalStreamState::Open = self.signal_stream_state
        {
            let signal_arrival = SignalArrival::from(self.signal_stream.next().await);
            self.keep_arrived_signal(signal_arrival)?;
        }
        Ok(())
    }

    pub(crate) fn take_signals(&mut self) -> Result<SignalBatch, LinkFailure> {
        let mut stream_state = self.signal_stream_state;
        let arrivals: Vec<SignalArrival> = iter::from_fn(|| match stream_state {
            SignalStreamState::Open => {
                let arrival = SignalArrival::from(self.signal_stream.next().now_or_never()?);
                if let SignalArrival::StreamEnded = arrival {
                    stream_state = SignalStreamState::Ended;
                }
                Some(arrival)
            }
            SignalStreamState::Ended => None,
        })
        .collect();
        arrivals
            .into_iter()
            .try_for_each(|arrival| self.keep_arrived_signal(arrival))?;
        let signals = mem::take(&mut self.early_signals);
        Ok(match self.signal_stream_state {
            SignalStreamState::Open => SignalBatch::Open(signals),
            SignalStreamState::Ended => SignalBatch::Closed(signals),
        })
    }

    async fn next_signals(&mut self) -> Result<SignalBatch, LinkFailure> {
        self.wait_for_signals().await?;
        self.take_signals()
    }

    pub(crate) fn into_signal_batches(
        self,
    ) -> impl Stream<Item = Result<Vec<Signal>, LinkFailure>> {
        unfold_carrying(self, |mut connection| async move {
            match connection.next_signals().await {
                Ok(SignalBatch::Open(signals)) => Some(CarriedItem {
                    item: Ok(signals),
                    state: connection,
                }),
                Ok(SignalBatch::Closed(_)) => None,
                Err(failure) => Some(CarriedItem {
                    item: Err(failure),
                    state: connection,
                }),
            }
        })
    }
}

fn parse_signal(message: &Message) -> BusMessage {
    let header = message.header();
    let (MessageType::Signal, Some(interface), Some(member), Some(path)) = (
        header.message_type(),
        header.interface(),
        header.member(),
        header.path(),
    ) else {
        return BusMessage::Unrelated;
    };
    match (interface.as_str(), member.as_str()) {
        (MANAGER_INTERFACE, "JobNew") => {
            let (id, job, unit): (u32, OwnedObjectPath, String) = message
                .body()
                .deserialize()
                .expect("systemd sends JobNew with an id, a job path and a unit name");
            BusMessage::Signal(Signal::JobNew { id, job, unit })
        }
        (MANAGER_INTERFACE, "JobRemoved") => {
            let (id, _job, unit, result): (u32, OwnedObjectPath, String, String) =
                message.body().deserialize().expect(
                    "systemd sends JobRemoved with an id, a job path, a unit name and a result",
                );
            BusMessage::Signal(Signal::JobRemoved {
                id,
                unit,
                result: job_result_from(&result),
            })
        }
        (MANAGER_INTERFACE, "StartupFinished") => BusMessage::Signal(Signal::BootFinished),
        (PROPERTIES_INTERFACE, "PropertiesChanged") => {
            let (changed_interface, changed, _invalidated): (String, UnitProperties, Vec<String>) =
                message.body().deserialize().expect(
                    "PropertiesChanged carries an interface, changed and invalidated properties",
                );
            if changed_interface == UNIT_INTERFACE {
                BusMessage::Signal(Signal::UnitChanged {
                    path: OwnedObjectPath::from(path.to_owned()),
                    activity: Activity::from(&changed),
                })
            } else {
                BusMessage::Unrelated
            }
        }
        _ => BusMessage::Unrelated,
    }
}
