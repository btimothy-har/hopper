use crate::{AgentId, FloorId, JobId, WorksiteKey};

/// Who is asking, as the server worked it out from their credential. Never built from anything the request says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// The person Hopper works for.
    Human,
    /// Runs one floor and sends its jobs out.
    Foreman { agent: AgentId, floor: FloorId },
    /// The agent in one open job, held to its floor's worksite.
    Operator {
        agent: AgentId,
        job: JobId,
        floor: FloorId,
        worksite: WorksiteKey,
    },
}

impl Caller {
    pub fn floor(&self) -> Option<&FloorId> {
        match self {
            Self::Human => None,
            Self::Foreman { floor, .. } | Self::Operator { floor, .. } => Some(floor),
        }
    }

    pub fn job(&self) -> Option<&JobId> {
        match self {
            Self::Operator { job, .. } => Some(job),
            Self::Human | Self::Foreman { .. } => None,
        }
    }

    /// The person and the foremen decide what is worked on. Operators do the work.
    pub fn runs_the_board(&self) -> bool {
        !matches!(self, Self::Operator { .. })
    }

    /// An operator acts only in its floor's worksite. A foreman may reach other worksites on purpose, to file or tidy
    /// there.
    pub fn may_act_in(&self, worksite: &WorksiteKey) -> bool {
        match self {
            Self::Human | Self::Foreman { .. } => true,
            Self::Operator { worksite: own, .. } => own == worksite,
        }
    }

    /// The holder this caller becomes by claiming a ticket.
    pub fn as_holder(&self) -> Holder {
        match self {
            Self::Human => Holder::Human,
            Self::Foreman { agent, floor } => Holder::Foreman {
                agent: agent.clone(),
                floor: floor.clone(),
            },
            Self::Operator {
                agent, job, floor, ..
            } => Holder::Operator {
                agent: agent.clone(),
                job: job.clone(),
                floor: floor.clone(),
            },
        }
    }

    pub fn as_actor(&self) -> Actor {
        match self {
            Self::Human => Actor::Human,
            Self::Foreman { agent, .. } | Self::Operator { agent, .. } => {
                Actor::Agent(agent.clone())
            }
        }
    }
}

/// Who holds a ticket. A job keeps its hold when its operator restarts, so an operator is matched by job and never by
/// session or terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    Human,
    Foreman {
        agent: AgentId,
        floor: FloorId,
    },
    Operator {
        agent: AgentId,
        job: JobId,
        floor: FloorId,
    },
}

impl Holder {
    pub fn is(&self, caller: &Caller) -> bool {
        match (self, caller) {
            (Self::Human, Caller::Human) => true,
            (Self::Foreman { agent, .. }, Caller::Foreman { agent: who, .. }) => agent == who,
            (Self::Operator { job, .. }, Caller::Operator { job: who, .. }) => job == who,
            _ => false,
        }
    }

    pub fn floor(&self) -> Option<&FloorId> {
        match self {
            Self::Human => None,
            Self::Foreman { floor, .. } | Self::Operator { floor, .. } => Some(floor),
        }
    }

    pub fn job(&self) -> Option<&JobId> {
        match self {
            Self::Operator { job, .. } => Some(job),
            Self::Human | Self::Foreman { .. } => None,
        }
    }

    /// How a refusal names the holder. Never by a Job's name, which is text an agent chose, nor by an id, which no tool
    /// takes.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Human => "the person".to_owned(),
            Self::Foreman { .. } => "the Foreman".to_owned(),
            Self::Operator { .. } => "a Job: read_ticket says which".to_owned(),
        }
    }
}

/// Who wrote a ticket, an update or a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    Human,
    /// Hopper itself, for example when a session ends and its tickets go back to the queue.
    Program,
    Agent(AgentId),
}
