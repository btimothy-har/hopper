//! The shapes that cross the wire. No rules live here: a field that holds a checked word uses the domain's own type, so
//! a malformed id or an unknown state never gets past reading the request.

mod agents;
mod blueprints;
mod changes;
mod conversations;
mod outbox;
mod people;
mod routines;
mod scratchpad;
mod settings;
mod sign_in;
mod tickets;
mod unread;
mod walkthroughs;
mod worksites;

pub use agents::{
    Agent, AgentState, AgentTerminal, AgentsResponse, Copy, OpenJob, PressKey, Said, Screen,
    StartForeman, TerminalKey, TranscriptEntry, TranscriptResponse, TryAgain, WaitingResponse,
    WaitsFor,
};
pub use blueprints::{ActOnBlueprint, Blueprint, BlueprintsResponse, CheckAccount};
pub use changes::{Change, ChangeBody, FeedPosition};
pub use conversations::{
    Attachment, ChannelSummary, ChannelSummaryResponse, Conversation, ConversationKind,
    ConversationsResponse, EditChannel, ListedChannel, MarkRead, OpenChannel, Post, PostsResponse,
    Progress, Receipt, WritePost,
};
pub use outbox::{
    ActOnText, KeepTextComment, OutboxDetail, OutboxResponse, OutboxText, RemarkWords,
    SentTextComments, TextComment, TextVersion, for_the_command, read_outbox_draft,
};
pub use people::{JobRef, Person};
pub use routines::{EditRoutine, Routine, RoutinesResponse};
pub use scratchpad::{EntriesResponse, Entry};
pub use settings::{
    CopiesChoice, EditSettings, EngineChoice, EngineState, EnginesResponse, ModelChoice,
    ModelsChoice, ModelsOffered, OfferedModel, SettingsResponse,
};
pub use sign_in::{CodeResponse, LinkResponse, Me, SignIn, SignInByLink};
pub use tickets::{
    ActOnTicket, AssignResponse, AssignTicket, ChildCount, EditTicket, FileTicket, LabelsResponse,
    Link, SeenHolder, Ticket, TicketAction, TicketDetail, TicketLabel, TicketRef, TicketsResponse,
};
pub use walkthroughs::{
    ChangedFile, Comment, CommentsResponse, DiffResponse, EditComment, KeepComment, ReadComments,
    SentComments, Walkthrough, WalkthroughDetail, WalkthroughFile, WalkthroughsResponse,
    read_draft,
};
pub use worksites::{
    ActOnWorksite, AddWorksite, ChangeFolder, Export, ExportWorksite, FolderLook, FolderResponse,
    Import, LookAtFolder, RenameWorksite, TakeIn, Worksite, WorksiteAction, WorksitesResponse,
};

use serde::{Deserialize, Serialize};

/// Why a request was refused or failed. The HTTP status says the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// The request is malformed whoever sends it.
    Invalid,
    /// No credential, or one that no longer counts. Sign in again.
    Unauthorized,
    /// This caller may not do it.
    Forbidden,
    /// It names something that does not exist.
    NotFound,
    /// It does not fit the current state. Reading again may show why.
    Conflict,
    /// Something that Hopper needs on this machine does not answer, such as what runs the agents. The message says
    /// what to do.
    Unavailable,
    /// Hopper failed. The reason is in its log.
    Internal,
}

/// The body of every refused or failed request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: ErrorKind,
    /// Written for whoever asked, and says what to do next.
    pub message: String,
}

#[cfg(test)]
mod tests;
