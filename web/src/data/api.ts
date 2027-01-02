import type {
  ActOnText,
  ActOnTicket,
  ActOnWorksite,
  AddWorksite,
  Agent,
  AgentId,
  AgentsResponse,
  AssignResponse,
  AssignTicket,
  Attachment,
  BlueprintsResponse,
  Change,
  ChangeFolder,
  ChannelSummaryResponse,
  CheckAccount,
  Comment,
  CommentsResponse,
  Conversation,
  ConversationsResponse,
  DiffResponse,
  EditChannel,
  EditComment,
  EditRoutine,
  EditSettings,
  EditTicket,
  EnginesResponse,
  EntriesResponse,
  ErrorKind,
  ErrorResponse,
  Export,
  ExportWorksite,
  FileTicket,
  FolderLook,
  FolderResponse,
  Import,
  KeepComment,
  KeepTextComment,
  LookAtFolder,
  OpenChannel,
  OutboxDetail,
  OutboxNumber,
  OutboxResponse,
  Post,
  PostsResponse,
  PressKey,
  RenameWorksite,
  Routine,
  RoutinesResponse,
  Screen,
  SettingsResponse,
  SignIn,
  SignInByLink,
  StartForeman,
  TakeIn,
  TextComment,
  Ticket,
  TicketDetail,
  TicketNumber,
  TicketState,
  TicketsResponse,
  TranscriptResponse,
  WalkthroughDetail,
  WalkthroughNumber,
  WalkthroughsResponse,
  Worksite,
  WorksiteKey,
  WorksitesResponse,
  WritePost,
} from "../wire";

/** Why a request did not work. The message can always be shown as it is. */
export class ApiError extends Error {
  readonly kind: ErrorKind | "unreachable";

  constructor(kind: ErrorKind | "unreachable", message: string) {
    super(message);
    this.name = "ApiError";
    this.kind = kind;
  }
}

/** Whether the answer got lost, so that nobody knows if the request was carried out. */
export const isUnreachable = (error: unknown) =>
  error instanceof ApiError && error.kind === "unreachable";

/** Whether the server has nothing at that address, or no longer. */
export const isGone = (error: unknown) => error instanceof ApiError && error.kind === "not_found";

/** Waits for something that is not safe to do twice. When its answer got lost, it says to `look` before a next try. */
export async function mayBeLost(answer: Promise<unknown>, look: string): Promise<void> {
  try {
    await answer;
  } catch (error) {
    if (!isUnreachable(error)) throw error;
    throw new Error(
      `The answer got lost, so this may have happened or not. ${look} before you try again.`,
    );
  }
}

type Fetch = (path: string, init?: RequestInit) => Promise<Response>;

async function failure(response: Response): Promise<ApiError> {
  try {
    const body = (await response.json()) as Partial<ErrorResponse>;
    if (typeof body.error === "string" && typeof body.message === "string") {
      return new ApiError(body.error, body.message);
    }
  } catch {
    // Something in between answered, not Hopper.
  }
  return new ApiError("unreachable", `Hopper could not be reached (${response.status}).`);
}

/** What an answer is read as. */
export type ReadAs = "json" | "text";

/** One request. `onSignedOut` hears of every answer that says the sign-in is over. */
export function createRequest(
  fetch: Fetch,
  onSignedOut: () => void,
): <T>(method: string, path: string, body?: unknown, as?: ReadAs) => Promise<T> {
  return async <T>(method: string, path: string, body?: unknown, as: ReadAs = "json") => {
    let response: Response;
    try {
      response = await fetch(path, {
        method,
        // A file goes as it is.
        ...(body instanceof Blob && { body }),
        ...(body !== undefined &&
          !(body instanceof Blob) && {
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(body),
          }),
      });
    } catch {
      throw new ApiError("unreachable", "Hopper did not answer. Try again.");
    }
    if (!response.ok) {
      const error = await failure(response);
      if (error.kind === "unauthorized") onSignedOut();
      throw error;
    }
    if (response.status === 204) return undefined as T;
    try {
      if (as === "text") return (await response.text()) as T;
      return (await response.json()) as T;
    } catch {
      throw new ApiError("unreachable", "The answer was cut short. Try again.");
    }
  };
}

type Params = Record<string, string | number | boolean | null | undefined>;

export function withQuery(path: string, params: Params): string {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(params)) {
    if (value !== null && value !== undefined) query.set(name, String(value));
  }
  const text = query.toString();
  return text ? `${path}?${text}` : path;
}

/** Something to read, and which changes make it worth reading again. */
export interface Query<T> {
  path: string;
  /** JSON, if it does not say. */
  as?: ReadAs;
  touchedBy: (change: Change, held: T) => boolean;
}

const aboutTickets = (change: Change) => change.type.startsWith("ticket_");
const within = (worksite: WorksiteKey | null, change: Change) =>
  worksite === null || change.worksite === worksite;
/**
 * One that comes from another machine brings its tickets, agents and conversations along at once. The same goes for one
 * that is made inactive or active, or has another folder.
 */
const comes = ({ type }: Change) => type === "worksite_added" || type === "worksite_changed";

/** Where a file is that came with a walkthrough. A picture is loaded from there by the browser. */
export const walkthroughFile = (worksite: WorksiteKey, number: WalkthroughNumber, name: string) =>
  withQuery(`/api/v1/walkthroughs/${number}/file`, { worksite, name });

export const queries = {
  worksites: (): Query<WorksitesResponse> => ({
    path: "/api/v1/worksites",
    touchedBy: comes,
  }),

  /** Whether its folder is there. Nothing tells of one that goes, but an agent may notice. */
  folder: (worksite: WorksiteKey): Query<FolderResponse> => ({
    path: withQuery("/api/v1/worksites/folder", { worksite }),
    touchedBy: (change) =>
      change.worksite === worksite && (comes(change) || change.type === "agent_changed"),
  }),

  /** By name. Archiving a channel puts its routines to rest. */
  routines: (worksite: WorksiteKey): Query<RoutinesResponse> => ({
    path: withQuery("/api/v1/routines", { worksite }),
    touchedBy: (change) =>
      (change.type === "routines_changed" || change.type === "channel_changed") &&
      change.worksite === worksite,
  }),

  settings: (): Query<SettingsResponse> => ({
    path: "/api/v1/settings",
    touchedBy: () => false,
  }),

  engines: (): Query<EnginesResponse> => ({ path: "/api/v1/engines", touchedBy: () => false }),

  tickets: (filter: {
    worksite: WorksiteKey | null;
    states?: readonly TicketState[];
  }): Query<TicketsResponse> => ({
    path: withQuery("/api/v1/tickets", {
      worksite: filter.worksite,
      state: filter.states?.join(","),
    }),
    touchedBy: (change) =>
      (aboutTickets(change) || comes(change)) && within(filter.worksite, change),
  }),

  // Tickets around it are part of the answer, so any ticket in the worksite counts.
  ticket: (worksite: WorksiteKey, number: TicketNumber): Query<TicketDetail> => ({
    path: withQuery(`/api/v1/tickets/${number}`, { worksite }),
    touchedBy: (change) => aboutTickets(change) && within(worksite, change),
  }),

  conversations: (archived = false): Query<ConversationsResponse> => ({
    path: withQuery("/api/v1/conversations", { archived: archived || null }),
    touchedBy: (change) =>
      change.type !== "scratchpad_changed" &&
      change.type !== "blueprint_changed" &&
      change.type !== "routines_changed" &&
      change.type !== "summary_changed",
  }),

  // An agent carries the tickets it holds.
  agents: (filter: { worksite: WorksiteKey | null; closed?: boolean }): Query<AgentsResponse> => ({
    path: withQuery("/api/v1/agents", { worksite: filter.worksite, closed: filter.closed || null }),
    touchedBy: (change) =>
      (change.type === "agent_changed" || aboutTickets(change) || comes(change)) &&
      within(filter.worksite, change),
  }),

  agent: (id: AgentId): Query<Agent> => ({
    path: `/api/v1/agents/${id}`,
    touchedBy: (change, held) =>
      change.type === "agent_changed"
        ? change.agent_id === id
        : aboutTickets(change) && within(held.worksite, change),
  }),

  /** The blueprints of one Job, also those that are over. */
  blueprints: (agent: AgentId): Query<BlueprintsResponse> => ({
    path: withQuery("/api/v1/blueprints", { agent, over: true }),
    touchedBy: (change) => change.type === "blueprint_changed",
  }),

  /** What the time of one run of a check went on. Its record does not change any more. */
  checkAccount: (blueprint: number, step: number, run: number): Query<CheckAccount> => ({
    path: `/api/v1/blueprints/${blueprint}/steps/${step}/checks/${run}/account`,
    touchedBy: () => false,
  }),

  scratchpad: (id: AgentId, worksite: WorksiteKey): Query<EntriesResponse> => ({
    path: `/api/v1/agents/${id}/scratchpad`,
    touchedBy: (change) => change.type === "scratchpad_changed" && change.worksite === worksite,
  }),

  /** What the person sees on top of a channel. How many posts came since is part of it. */
  summary: (channel: number): Query<ChannelSummaryResponse> => ({
    path: `/api/v1/channels/${channel}/summary`,
    touchedBy: (change) =>
      (change.type === "summary_changed" || change.type === "posted") &&
      change.conversation_id === channel,
  }),

  /** The newest first, in every worksite. With words, those in which they are found, the best first. */
  walkthroughs: (search = ""): Query<WalkthroughsResponse> => ({
    path: withQuery("/api/v1/walkthroughs", { search: search || null, limit: 500 }),
    // Each has the title of its ticket.
    touchedBy: (change) =>
      change.type === "walkthrough_changed" || aboutTickets(change) || comes(change),
  }),

  /** How much in walkthroughs the person has not read. The answer has as little else as it can. */
  unreadWalkthroughs: (): Query<WalkthroughsResponse> => ({
    path: withQuery("/api/v1/walkthroughs", { limit: 1 }),
    touchedBy: (change) => change.type === "walkthrough_changed" || comes(change),
  }),

  /** Those of one ticket, the newest first. */
  ticketWalkthroughs: (
    worksite: WorksiteKey,
    ticket: TicketNumber,
  ): Query<WalkthroughsResponse> => ({
    path: withQuery("/api/v1/walkthroughs", { worksite, ticket }),
    touchedBy: (change) =>
      change.type === "walkthrough_changed" &&
      change.worksite === worksite &&
      change.ticket === ticket,
  }),

  walkthrough: (worksite: WorksiteKey, number: WalkthroughNumber): Query<WalkthroughDetail> => ({
    path: withQuery(`/api/v1/walkthroughs/${number}`, { worksite }),
    // One that is newer, and the ticket's title, are part of the answer.
    touchedBy: (change, held) =>
      change.worksite === worksite &&
      (change.type === "walkthrough_changed"
        ? change.number === number || change.ticket === held.walkthrough.ticket.number
        : aboutTickets(change) &&
          "number" in change &&
          change.number === held.walkthrough.ticket.number),
  }),

  /** The text of a file that came with a walkthrough, which never changes. */
  walkthroughFile: (
    worksite: WorksiteKey,
    number: WalkthroughNumber,
    name: string,
  ): Query<string> => ({
    path: walkthroughFile(worksite, number, name),
    as: "text",
    touchedBy: () => false,
  }),

  /** The files of the repository with their lines, or only the one at `path`. They never change either. */
  walkthroughDiff: (
    worksite: WorksiteKey,
    number: WalkthroughNumber,
    path: string | null = null,
  ): Query<DiffResponse> => ({
    path: withQuery(`/api/v1/walkthroughs/${number}/diff`, { worksite, path }),
    touchedBy: () => false,
  }),

  /** What is in the outbox, of every worksite. */
  outbox: (): Query<OutboxResponse> => ({
    path: "/api/v1/outbox",
    touchedBy: (change) => change.type === "outbox_changed" || comes(change),
  }),

  /** The texts of one ticket. */
  ticketTexts: (worksite: WorksiteKey, ticket: TicketNumber): Query<OutboxResponse> => ({
    path: withQuery("/api/v1/outbox", { worksite, ticket }),
    touchedBy: (change) =>
      change.type === "outbox_changed" && change.worksite === worksite && change.ticket === ticket,
  }),

  outboxText: (worksite: WorksiteKey, number: OutboxNumber): Query<OutboxDetail> => ({
    path: withQuery(`/api/v1/outbox/${number}`, { worksite }),
    touchedBy: (change) =>
      change.type === "outbox_changed" && change.worksite === worksite && change.number === number,
  }),

  posts: (conversation: number): Query<PostsResponse> => ({
    path: `/api/v1/conversations/${conversation}/posts`,
    touchedBy: (change, held) => {
      if (change.type === "summary_changed") return false;
      if ("conversation_id" in change) return change.conversation_id === conversation;
      const about = held.conversation;
      return (
        about.kind === "ticket" &&
        "number" in change &&
        change.number === about.number &&
        change.worksite === about.worksite
      );
    },
  }),
};

export function createApi(request: ReturnType<typeof createRequest>) {
  const ticketPath = (worksite: WorksiteKey, number: TicketNumber, rest = "") =>
    withQuery(`/api/v1/tickets/${number}${rest}`, { worksite });
  const walkthroughPath = (worksite: WorksiteKey, number: WalkthroughNumber, rest: string) =>
    withQuery(`/api/v1/walkthroughs/${number}${rest}`, { worksite });

  const outboxPath = (worksite: WorksiteKey, number: OutboxNumber, rest: string) =>
    withQuery(`/api/v1/outbox/${number}${rest}`, { worksite });

  return {
    signIn: (body: SignIn) => request<void>("POST", "/api/v1/sign-in", body),
    signInByLink: (body: SignInByLink) => request<void>("POST", "/api/v1/sign-in-by-link", body),
    signOut: () => request<void>("POST", "/api/v1/sign-out"),
    addWorksite: (body: AddWorksite) => request<Worksite>("POST", "/api/v1/worksites", body),
    renameWorksite: (body: RenameWorksite) => request<Worksite>("PATCH", "/api/v1/worksites", body),
    lookAtFolder: (body: LookAtFolder) =>
      request<FolderLook>("POST", "/api/v1/worksites/folder/look", body),
    changeFolder: (body: ChangeFolder) =>
      request<Worksite>("POST", "/api/v1/worksites/folder", body),
    actOnWorksite: (body: ActOnWorksite) => request<void>("POST", "/api/v1/worksites/act", body),
    /** Answers when the file is ready to be saved. */
    exportWorksite: (body: ExportWorksite) => request<Export>("POST", "/api/v1/exports", body),
    /** Sends such a file, and answers with what is in it. */
    sendWorksite: (file: File) => request<Import>("POST", "/api/v1/imports", file),
    takeIn: (id: string, body: TakeIn) => request<Worksite>("POST", `/api/v1/imports/${id}`, body),
    editSettings: (body: EditSettings) =>
      request<SettingsResponse>("PATCH", "/api/v1/settings", body),
    editRoutine: (id: number, body: EditRoutine) =>
      request<Routine>("PATCH", `/api/v1/routines/${id}`, body),
    removeRoutine: (id: number) => request<void>("DELETE", `/api/v1/routines/${id}`),
    fileTicket: (body: FileTicket) => request<Ticket>("POST", "/api/v1/tickets", body),
    editTicket: (worksite: WorksiteKey, number: TicketNumber, body: EditTicket) =>
      request<TicketDetail>("PATCH", ticketPath(worksite, number), body),
    act: (worksite: WorksiteKey, number: TicketNumber, body: ActOnTicket) =>
      request<Ticket>("POST", ticketPath(worksite, number, "/act"), body),
    withdraw: (worksite: WorksiteKey, number: TicketNumber) =>
      request<Ticket>("POST", ticketPath(worksite, number, "/withdraw")),
    assign: (worksite: WorksiteKey, number: TicketNumber, body: AssignTicket) =>
      request<AssignResponse>("POST", ticketPath(worksite, number, "/assign"), body),
    startForeman: (body: StartForeman) => request<Agent>("POST", "/api/v1/foremen", body),
    stopAgent: (id: AgentId) => request<Agent>("POST", `/api/v1/agents/${id}/stop`),
    restartAgent: (id: AgentId) => request<Agent>("POST", `/api/v1/agents/${id}/restart`),
    closeAgent: (id: AgentId) => request<Agent>("POST", `/api/v1/agents/${id}/close`),
    screen: (id: AgentId) => request<Screen>("GET", `/api/v1/agents/${id}/screen`),
    pressKey: (id: AgentId, body: PressKey) =>
      request<void>("POST", `/api/v1/agents/${id}/keys`, body),
    /** Without `from`, the transcript from its beginning. */
    transcript: (id: AgentId, from: string | null) =>
      request<TranscriptResponse>("GET", withQuery(`/api/v1/agents/${id}/transcript`, { from })),
    /** What was done in one run of a check. Steps and the runs of a step are counted from 1. */
    checkRecord: (blueprint: number, step: number, run: number, from: string | null) =>
      request<TranscriptResponse>(
        "GET",
        withQuery(`/api/v1/blueprints/${blueprint}/steps/${step}/checks/${run}/record`, { from }),
      ),
    openChannel: (body: OpenChannel) => request<Conversation>("POST", "/api/v1/channels", body),
    editChannel: (id: number, body: EditChannel) =>
      request<Conversation>("PATCH", `/api/v1/channels/${id}`, body),
    olderPosts: (conversation: number, before: number) =>
      request<PostsResponse>(
        "GET",
        withQuery(`/api/v1/conversations/${conversation}/posts`, { before }),
      ),
    sendFile: (file: File) =>
      request<Attachment>("POST", withQuery("/api/v1/attachments", { name: file.name }), file),
    writePost: (conversation: number, body: WritePost) =>
      request<Post>("POST", `/api/v1/conversations/${conversation}/posts`, body),
    keepComment: (worksite: WorksiteKey, number: WalkthroughNumber, body: KeepComment) =>
      request<Comment>("POST", walkthroughPath(worksite, number, "/comments"), body),
    editComment: (
      worksite: WorksiteKey,
      number: WalkthroughNumber,
      comment: number,
      body: EditComment,
    ) => request<Comment>("PATCH", walkthroughPath(worksite, number, `/comments/${comment}`), body),
    removeComment: (worksite: WorksiteKey, number: WalkthroughNumber, comment: number) =>
      request<void>("DELETE", walkthroughPath(worksite, number, `/comments/${comment}`)),
    sendComments: (worksite: WorksiteKey, number: WalkthroughNumber) =>
      request<CommentsResponse>("POST", walkthroughPath(worksite, number, "/send")),
    readComments: (worksite: WorksiteKey, number: WalkthroughNumber, through: number) =>
      request<void>("POST", walkthroughPath(worksite, number, "/read"), { through }),
    actOnText: (worksite: WorksiteKey, number: OutboxNumber, body: ActOnText) =>
      request<OutboxDetail>("POST", outboxPath(worksite, number, "/act"), body),
    keepTextComment: (worksite: WorksiteKey, number: OutboxNumber, body: KeepTextComment) =>
      request<TextComment>("POST", outboxPath(worksite, number, "/comments"), body),
    editTextComment: (
      worksite: WorksiteKey,
      number: OutboxNumber,
      comment: number,
      body: EditComment,
    ) => request<TextComment>("PATCH", outboxPath(worksite, number, `/comments/${comment}`), body),
    removeTextComment: (worksite: WorksiteKey, number: OutboxNumber, comment: number) =>
      request<void>("DELETE", outboxPath(worksite, number, `/comments/${comment}`)),
    markRead: (conversation: number, through: number) =>
      request<void>("POST", `/api/v1/conversations/${conversation}/read`, { through }),
  };
}
