//! Reads back the ids and words that the store wrote as text.

use crate::{Result, unreadable};
use hopper_domain::asked::Wish;
use hopper_domain::fleet::JobLevel;
use hopper_domain::tickets::TicketState;
use hopper_domain::{AgentId, AttachmentId, FloorId, JobId, SessionId, WorksiteKey};

pub(crate) fn agent_id(raw: &str) -> Result<AgentId> {
    AgentId::parse(raw).map_err(|_| unreadable("an agent"))
}

pub(crate) fn attachment_id(raw: &str) -> Result<AttachmentId> {
    AttachmentId::parse(raw).map_err(|_| unreadable("a file"))
}

pub(crate) fn job_id(raw: &str) -> Result<JobId> {
    JobId::parse(raw).map_err(|_| unreadable("a job"))
}

pub(crate) fn floor_id(raw: &str) -> Result<FloorId> {
    FloorId::parse(raw).map_err(|_| unreadable("a floor"))
}

pub(crate) fn session_id(raw: &str) -> Result<SessionId> {
    SessionId::parse(raw).map_err(|_| unreadable("a session"))
}

pub(crate) fn worksite_key(raw: &str) -> Result<WorksiteKey> {
    WorksiteKey::parse(raw).map_err(|_| unreadable("a worksite"))
}

pub(crate) fn wish(raw: &str) -> Result<Wish> {
    Wish::parse(raw).ok_or_else(|| unreadable("what is asked of an agent"))
}

pub(crate) fn job_level(raw: &str) -> Result<JobLevel> {
    JobLevel::parse(raw).ok_or_else(|| unreadable("a job's level"))
}

pub(crate) fn ticket_state(raw: &str) -> Result<TicketState> {
    TicketState::parse(raw).ok_or_else(|| unreadable("a ticket state"))
}
