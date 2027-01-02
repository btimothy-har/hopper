use crate::{Person, SentComments, SentTextComments};
use hopper_domain::attachments::AttachmentType;
use hopper_domain::tickets::{TicketNumber, TicketState, UpdateKind};
use hopper_domain::{AgentId, AttachmentId, WorksiteKey};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConversationKind {
    Channel {
        name: String,
        /// One line about what belongs here. Empty where nobody has said.
        description: String,
        archived_at: Option<i64>,
    },
    Ticket {
        number: TicketNumber,
        title: String,
        state: TicketState,
        /// The ticket it is under, if any: so a dot can be shown on that one too.
        parent: Option<TicketNumber>,
    },
    /// The person and one agent.
    Direct { agent: Person },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: i64,
    pub worksite: WorksiteKey,
    #[serde(flatten)]
    pub about: ConversationKind,
    /// Posts by others that the person has not read. A change of state on a ticket is not one of them.
    pub unread: u32,
    /// Posts by the person that no agent has answered. In a channel also those that no Foreman has had yet.
    pub unanswered: u32,
    /// The newest post the person has read, or 0.
    pub read_through: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationsResponse {
    pub conversations: Vec<Conversation>,
}

/// One entry in a conversation. A ticket's changes stand between the posts, in the order they happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub id: i64,
    /// What agents know it by and quote, and summaries too. It counts by worksite, as a ticket's number does, and stays
    /// when the worksite moves to another machine. The id does not.
    pub number: i64,
    pub author: Person,
    pub at: i64,
    /// May be empty when it records a change that needed no words.
    pub text: String,
    /// What this entry did to the ticket. Absent when somebody was only talking.
    pub change: Option<UpdateKind>,
    /// The agents it is for, and how far it got with each.
    pub receipts: Vec<Receipt>,
    /// The files that came with it, in the order they were given.
    pub attachments: Vec<Attachment>,
    /// The comments on a walkthrough that it brought. Its text only says their numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comments: Option<SentComments>,
    /// The same for the person's comments on a text in the outbox.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_comments: Option<SentTextComments>,
}

/// A file. It is sent before its post, and belongs to one post for good.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: AttachmentId,
    /// One line, to show and to save it under. It is no path.
    pub name: String,
    #[serde(rename = "type")]
    pub kind: AttachmentType,
    /// In bytes.
    pub size: u64,
    /// When the file itself was cleared away. Its name stays.
    pub removed_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub agent: Person,
    #[serde(flatten)]
    pub progress: Progress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "progress", rename_all = "snake_case")]
pub enum Progress {
    /// It waits for the agent.
    Posted,
    /// It entered a turn of the agent.
    Taken { at: i64 },
    /// The agent answered with the post that has the number `by`.
    Answered { at: i64, by: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostsResponse {
    pub conversation: Conversation,
    /// Oldest first.
    pub posts: Vec<Post>,
    /// There are posts before the first one here. Ask again with `before` set to its id.
    pub older: bool,
}

/// What the person sees on top of a channel when they come back to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelSummary {
    /// One or two paragraphs of plain prose, with an empty line between them.
    pub text: String,
    /// The newest post that was read for it.
    pub through: i64,
    /// When the posts were read for it. No post until then came after `through`.
    pub as_of: i64,
    /// How many posts there are after `through`, whoever wrote them.
    pub posts_since: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelSummaryResponse {
    /// Absent while the channel has none.
    pub summary: Option<ChannelSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenChannel {
    pub worksite: WorksiteKey,
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditChannel {
    /// What is absent stays as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// An empty one takes the description away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A channel as a Foreman is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedChannel {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WritePost {
    /// May be empty when a file comes with it.
    pub text: String,
    /// Chosen by the sender. Posting again with the same key answers with the first post and writes nothing, so a
    /// client that lost the answer can always send again.
    #[serde(default)]
    pub key: Option<String>,
    /// Agents that shall hear of it besides those who do anyway. Each has to be able to read it.
    #[serde(default)]
    pub mentions: Vec<AgentId>,
    /// Files that were sent before and are in no post yet.
    #[serde(default)]
    pub attachments: Vec<AttachmentId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkRead {
    pub through: i64,
}
