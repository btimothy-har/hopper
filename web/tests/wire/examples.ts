// Written by `make wire` from crates/protocol/tests/wire_examples.rs. Do not edit.

import type {
  ActOnBlueprint,
  ActOnText,
  ActOnTicket,
  ActOnWorksite,
  AddWorksite,
  Agent,
  AgentTerminal,
  AgentsResponse,
  AssignResponse,
  AssignTicket,
  Attachment,
  AttachmentType,
  Blueprint,
  BlueprintsResponse,
  Change,
  ChangeFolder,
  ChangeKind,
  ChannelSummary,
  ChannelSummaryResponse,
  CheckAccount,
  CloseReason,
  CodeResponse,
  CommentsResponse,
  Conversation,
  ConversationsResponse,
  Cut,
  DiffResponse,
  Draw,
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
  FeedPosition,
  FileTicket,
  FileType,
  FolderLook,
  FolderResponse,
  Import,
  Judge,
  KeepComment,
  KeepTextComment,
  LabelColour,
  LabelsResponse,
  LinkKind,
  LinkResponse,
  LookAtFolder,
  MarkRead,
  Me,
  OpenChannel,
  OpenJob,
  OutboxDetail,
  OutboxResponse,
  OutboxStage,
  Person,
  Place,
  PostsResponse,
  PressKey,
  ReadComments,
  RenameWorksite,
  RoutinesResponse,
  Screen,
  SeenHolder,
  SettingsResponse,
  Side,
  SignIn,
  SignInByLink,
  StartForeman,
  StepKind,
  TakeIn,
  TerminalKey,
  TextPlace,
  Thing,
  TicketDetail,
  TicketState,
  TicketsResponse,
  Told,
  TranscriptEntry,
  TranscriptResponse,
  Unsure,
  UpdateKind,
  WaitingResponse,
  WaitsFor,
  WalkthroughDetail,
  WalkthroughsResponse,
  WorksitesResponse,
  WritePost,
} from "../../src/wire";

export const errorKinds = {
  conflict: true,
  forbidden: true,
  internal: true,
  invalid: true,
  not_found: true,
  unauthorized: true,
  unavailable: true,
} satisfies Record<ErrorKind, true>;

export const ticketStates = {
  blocked: true,
  claimed: true,
  closed: true,
  done: true,
  new: true,
  ready: true,
} satisfies Record<TicketState, true>;

export const closeReasons = {
  completed: true,
  dropped: true,
  merged: true,
} satisfies Record<CloseReason, true>;

export const labelColours = {
  blue: true,
  cyan: true,
  green: true,
  magenta: true,
  red: true,
  yellow: true,
} satisfies Record<LabelColour, true>;

export const linkKinds = {
  branch: true,
  pull: true,
} satisfies Record<LinkKind, true>;

export const updateKinds = {
  block: true,
  claim: true,
  close: true,
  done: true,
  filed: true,
  promote: true,
  release: true,
  release_session_end: true,
  rerank: true,
  return: true,
  takeover: true,
} satisfies Record<UpdateKind, true>;

export const refused = {
  "error": "conflict",
  "message": "ticket #4 is closed"
} satisfies ErrorResponse;

export const people = [
  {
    "kind": "human"
  },
  {
    "kind": "program"
  },
  {
    "kind": "foreman",
    "agent_id": "ag_0000000000000001",
    "floor_id": "fl_0000000000000001"
  },
  {
    "kind": "operator",
    "agent_id": "ag_0000000000000002",
    "floor_id": "fl_0000000000000001",
    "job": {
      "id": "jb_0000000000000001",
      "name": "kestrel"
    }
  }
] satisfies Person[];

export const peopleForms = {
  foreman: true,
  human: true,
  operator: true,
  program: true,
} satisfies Record<Person["kind"], true>;

export const me = {
  "person": {
    "kind": "human"
  }
} satisfies Me;

export const link = {
  "path": "/sign-in#t=0123456789abcdef"
} satisfies LinkResponse;

export const code = {
  "code": "012345"
} satisfies CodeResponse;

export const signIn = {
  "code": "012 345"
} satisfies SignIn;

export const signInByLink = {
  "token": "0123456789abcdef"
} satisfies SignInByLink;

export const worksites = {
  "worksites": [
    {
      "key": "/work/repo",
      "label": "repo",
      "former": [
        "/work/old"
      ]
    }
  ],
  "inactive": [
    {
      "key": "/work/repo",
      "label": "old",
      "former": []
    }
  ]
} satisfies WorksitesResponse;

export const actOnWorksite = {
  "worksite": "/work/repo",
  "action": "make_inactive"
} satisfies ActOnWorksite;

export const addWorksite = {
  "key": "/work/repo",
  "label": "Main"
} satisfies AddWorksite;

export const renameWorksite = {
  "worksite": "/work/repo",
  "label": "Main"
} satisfies RenameWorksite;

export const lookAtFolder = {
  "worksite": "/work/repo",
  "folder": "/work/renamed"
} satisfies LookAtFolder;

export const changeFolder = {
  "worksite": "/work/repo",
  "folder": "/work/renamed",
  "label": "shop"
} satisfies ChangeFolder;

export const folderLook = {
  "restarts": [
    {
      "kind": "foreman",
      "agent_id": "ag_0000000000000001",
      "floor_id": "fl_0000000000000001"
    }
  ],
  "new_checkout": true
} satisfies FolderLook;

export const folder = {
  "is_there": false
} satisfies FolderResponse;

export const exportWorksite = {
  "worksite": "/work/repo"
} satisfies ExportWorksite;

export const exportedFile = {
  "id": "00000000000000a1",
  "size": 52000,
  "open_jobs": [
    "kestrel"
  ]
} satisfies Export;

export const importedFile = {
  "id": "00000000000000a2",
  "name": "repo",
  "folder": "/old/repo",
  "made_at": 1800000000000,
  "channels": 2,
  "tickets": 14,
  "posts": 230,
  "notes": 9,
  "routines": 1,
  "open_jobs": [
    "kestrel"
  ],
  "setup": "make ready",
  "had_copies_folder": true
} satisfies Import;

export const takeIn = {
  "folder": "/work/repo",
  "with_setup": true
} satisfies TakeIn;

export const settings = {
  "file": "/home/me/.config/hopper/settings.json",
  "version": "00",
  "problem": null,
  "engines": {
    "foreman": null,
    "operator": "one",
    "checker": null
  },
  "worksite_engines": {
    "/work/repo": {
      "foreman": null,
      "operator": "one",
      "checker": null
    }
  },
  "models": {
    "one": {
      "foreman": {
        "model": null,
        "effort": null
      },
      "job_high": {
        "model": "a-model",
        "effort": "high"
      },
      "job_default": {
        "model": null,
        "effort": null
      },
      "job_low": {
        "model": null,
        "effort": null
      },
      "checker": {
        "model": null,
        "effort": null
      },
      "summary": {
        "model": null,
        "effort": null
      },
      "subagents": {
        "model": null,
        "effort": null
      }
    }
  },
  "worksite_models": {
    "/work/repo": {
      "one": {
        "foreman": {
          "model": null,
          "effort": null
        },
        "job_high": {
          "model": "a-model",
          "effort": "high"
        },
        "job_default": {
          "model": null,
          "effort": null
        },
        "job_low": {
          "model": null,
          "effort": null
        },
        "checker": {
          "model": null,
          "effort": null
        },
        "summary": {
          "model": null,
          "effort": null
        },
        "subagents": {
          "model": null,
          "effort": null
        }
      }
    }
  },
  "copies": {
    "/work/repo": {
      "folder": "/big/copies",
      "only": [
        "libs/shared"
      ]
    }
  },
  "check_minutes": 60,
  "leftover_days": 30,
  "backups": 7,
  "log_days": 7,
  "port": 7430,
  "hosts": [
    "job.example.net"
  ],
  "setup": {
    "/work/repo": "make"
  },
  "waits_for_restart": [
    "port"
  ],
  "known_engines": [
    "one",
    "two"
  ]
} satisfies SettingsResponse;

export const editSettings = {
  "version": "00",
  "engines": {
    "foreman": null,
    "operator": "one",
    "checker": null
  },
  "worksite_engines": {
    "/work/repo": {
      "foreman": null,
      "operator": "one",
      "checker": null
    }
  },
  "models": {
    "one": {
      "foreman": {
        "model": null,
        "effort": null
      },
      "job_high": {
        "model": "a-model",
        "effort": "high"
      },
      "job_default": {
        "model": null,
        "effort": null
      },
      "job_low": {
        "model": null,
        "effort": null
      },
      "checker": {
        "model": null,
        "effort": null
      },
      "summary": {
        "model": null,
        "effort": null
      },
      "subagents": {
        "model": null,
        "effort": null
      }
    }
  },
  "worksite_models": {
    "/work/repo": {
      "one": {
        "foreman": {
          "model": null,
          "effort": null
        },
        "job_high": {
          "model": "a-model",
          "effort": "high"
        },
        "job_default": {
          "model": null,
          "effort": null
        },
        "job_low": {
          "model": null,
          "effort": null
        },
        "checker": {
          "model": null,
          "effort": null
        },
        "summary": {
          "model": null,
          "effort": null
        },
        "subagents": {
          "model": null,
          "effort": null
        }
      }
    }
  },
  "copies": {
    "/work/repo": {
      "folder": "/big/copies",
      "only": [
        "libs/shared"
      ]
    }
  },
  "setup": {
    "/work/repo": "make"
  },
  "check_minutes": 90,
  "leftover_days": 0,
  "backups": 3,
  "log_days": null,
  "hosts": [
    "box.example.net"
  ]
} satisfies EditSettings;

export const engines = {
  "engines": [
    {
      "name": "one",
      "version": "1.2",
      "problem": null,
      "offers": {
        "models": [
          {
            "name": "maker/a-model",
            "label": "A model",
            "group": "maker",
            "efforts": [
              "low"
            ]
          }
        ],
        "models_problem": "the list could not be read",
        "efforts": [
          "low",
          "high"
        ],
        "subagent_model": true,
        "subagent_effort": false
      }
    },
    {
      "name": "two",
      "version": null,
      "problem": "two is not installed",
      "offers": null
    }
  ]
} satisfies EnginesResponse;

export const tickets = {
  "tickets": [
    {
      "worksite": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "new",
      "rank": null,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": null,
      "closed_as": null,
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "worksite": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "ready",
      "rank": 1,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": null,
      "closed_as": null,
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "worksite": "/work/repo",
      "number": 7,
      "conversation_id": 12,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "claimed",
      "rank": null,
      "holder": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "held_since": 1800000050000,
      "assigned_to": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      },
      "done_by": null,
      "closed_as": null,
      "filed_by": {
        "kind": "foreman",
        "agent_id": "ag_0000000000000001",
        "floor_id": "fl_0000000000000001"
      },
      "parent": 4,
      "children": {
        "all": 2,
        "closed": 1
      },
      "open_waits": [
        5
      ],
      "labels": [
        {
          "name": "web",
          "colour": "cyan"
        }
      ],
      "branch": "job/show-the-queue",
      "pull": "https://example.com/pull/7",
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "worksite": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "done",
      "rank": null,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "closed_as": null,
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    },
    {
      "worksite": "/work/repo",
      "number": 4,
      "conversation_id": 9,
      "title": "Show the queue",
      "body": "On the board, in order.",
      "state": "closed",
      "rank": null,
      "holder": null,
      "held_since": null,
      "assigned_to": null,
      "done_by": null,
      "closed_as": "completed",
      "filed_by": {
        "kind": "human"
      },
      "parent": null,
      "children": {
        "all": 0,
        "closed": 0
      },
      "open_waits": [],
      "labels": [],
      "branch": null,
      "pull": null,
      "created_at": 1800000000000,
      "updated_at": 1800000000000
    }
  ],
  "more": false
} satisfies TicketsResponse;

export const ticketDetail = {
  "worksite": "/work/repo",
  "number": 7,
  "conversation_id": 12,
  "title": "Show the queue",
  "body": "On the board, in order.",
  "state": "claimed",
  "rank": null,
  "holder": {
    "kind": "operator",
    "agent_id": "ag_0000000000000002",
    "floor_id": "fl_0000000000000001",
    "job": {
      "id": "jb_0000000000000001",
      "name": "kestrel"
    }
  },
  "held_since": 1800000050000,
  "assigned_to": {
    "id": "jb_0000000000000001",
    "name": "kestrel"
  },
  "done_by": null,
  "closed_as": null,
  "filed_by": {
    "kind": "foreman",
    "agent_id": "ag_0000000000000001",
    "floor_id": "fl_0000000000000001"
  },
  "parent": 4,
  "children": {
    "all": 2,
    "closed": 1
  },
  "open_waits": [
    5
  ],
  "labels": [
    {
      "name": "web",
      "colour": "cyan"
    }
  ],
  "branch": "job/show-the-queue",
  "pull": "https://example.com/pull/7",
  "created_at": 1800000000000,
  "updated_at": 1800000000000,
  "parent_ticket": {
    "number": 4,
    "title": "Show the queue",
    "state": "new",
    "closed_as": null
  },
  "child_tickets": [
    {
      "number": 5,
      "title": "Store the queue",
      "state": "closed",
      "closed_as": "merged"
    }
  ],
  "waits_for": [
    {
      "number": 5,
      "title": "Store the queue",
      "state": "closed",
      "closed_as": "merged"
    }
  ],
  "links": [
    {
      "kind": "branch",
      "value": "job/show-the-queue",
      "author": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "at": 1800000060000
    }
  ]
} satisfies TicketDetail;

export const fileTicket = {
  "worksite": "/work/repo",
  "title": "Show the queue",
  "body": "On the board, in order.",
  "parent": null,
  "waits_for": [
    5
  ],
  "labels": [
    "web"
  ],
  "key": "a-key-of-its-own"
} satisfies FileTicket;

export const actions = [
  {
    "action": "promote",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "promote",
    "rank": 2,
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "rerank",
    "rank": 1,
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "claim",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "block",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "finish",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "release",
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "return",
    "rank": 1,
    "text": "why",
    "branch": null,
    "pull": null
  },
  {
    "action": "close",
    "reason": "merged",
    "text": "why",
    "branch": null,
    "pull": null
  }
] satisfies ActOnTicket[];

export const actionsForms = {
  block: true,
  claim: true,
  close: true,
  finish: true,
  promote: true,
  release: true,
  rerank: true,
  return: true,
} satisfies Record<ActOnTicket["action"], true>;

export const editTicket = {
  "title": "Show the whole queue",
  "body": "In order.",
  "parent": null,
  "waits_for": [],
  "labels": [
    "web"
  ]
} satisfies EditTicket;

export const editNothing = {} satisfies EditTicket;

export const seenHolders = [
  {
    "kind": "human"
  },
  {
    "kind": "foreman",
    "agent_id": "ag_0000000000000001"
  },
  {
    "kind": "operator",
    "job_id": "jb_0000000000000001"
  }
] satisfies SeenHolder[];

export const seenHoldersForms = {
  foreman: true,
  human: true,
  operator: true,
} satisfies Record<SeenHolder["kind"], true>;

export const assignTicket = {
  "job_id": "jb_0000000000000001",
  "text": "Start in list.rs.",
  "rules": [
    12
  ],
  "limits": [
    "Leave the API as it is."
  ],
  "blueprint": "needed",
  "seen_holder": {
    "kind": "human"
  },
  "key": "a-key-of-its-own"
} satisfies AssignTicket;

export const assigned = {
  "assigned": true,
  "ticket": {
    "worksite": "/work/repo",
    "number": 7,
    "conversation_id": 12,
    "title": "Show the queue",
    "body": "On the board, in order.",
    "state": "claimed",
    "rank": null,
    "holder": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "held_since": 1800000050000,
    "assigned_to": {
      "id": "jb_0000000000000001",
      "name": "kestrel"
    },
    "done_by": null,
    "closed_as": null,
    "filed_by": {
      "kind": "foreman",
      "agent_id": "ag_0000000000000001",
      "floor_id": "fl_0000000000000001"
    },
    "parent": 4,
    "children": {
      "all": 2,
      "closed": 1
    },
    "open_waits": [
      5
    ],
    "labels": [
      {
        "name": "web",
        "colour": "cyan"
      }
    ],
    "branch": "job/show-the-queue",
    "pull": "https://example.com/pull/7",
    "created_at": 1800000000000,
    "updated_at": 1800000000000
  }
} satisfies AssignResponse;

export const labels = {
  "labels": [
    {
      "name": "web",
      "colour": "cyan"
    }
  ]
} satisfies LabelsResponse;

export const routines = {
  "routines": [
    {
      "id": 4,
      "worksite": "/work/repo",
      "name": "Morning look",
      "words": "Look at the open pull requests, the board and anything that got stuck.",
      "channel": "general",
      "channel_archived": false,
      "days": [
        "monday",
        "friday"
      ],
      "time": "08:00",
      "zone": "Europe/Berlin",
      "next_at": 1800000000000,
      "last_run_at": 1799900000000
    },
    {
      "id": 4,
      "worksite": "/work/repo",
      "name": "Morning look",
      "words": "Look at the open pull requests, the board and anything that got stuck.",
      "channel": "general",
      "channel_archived": false,
      "days": [
        "monday",
        "friday"
      ],
      "time": "08:00",
      "zone": "Europe/Berlin",
      "next_at": null,
      "last_run_at": null
    }
  ]
} satisfies RoutinesResponse;

export const editRoutine = {
  "on": false
} satisfies EditRoutine;

export const conversations = [
  {
    "id": 1,
    "worksite": "/work/repo",
    "kind": "channel",
    "name": "general",
    "description": "What fits no other channel",
    "archived_at": null,
    "unread": 2,
    "unanswered": 1,
    "read_through": 0
  },
  {
    "id": 9,
    "worksite": "/work/repo",
    "kind": "ticket",
    "number": 4,
    "title": "Show the queue",
    "state": "new",
    "parent": 1,
    "unread": 2,
    "unanswered": 1,
    "read_through": 0
  },
  {
    "id": 12,
    "worksite": "/work/repo",
    "kind": "direct",
    "agent": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "unread": 2,
    "unanswered": 1,
    "read_through": 0
  }
] satisfies Conversation[];

export const conversationsForms = {
  channel: true,
  direct: true,
  ticket: true,
} satisfies Record<Conversation["kind"], true>;

export const conversationList = {
  "conversations": [
    {
      "id": 1,
      "worksite": "/work/repo",
      "kind": "channel",
      "name": "general",
      "description": "What fits no other channel",
      "archived_at": null,
      "unread": 2,
      "unanswered": 1,
      "read_through": 0
    },
    {
      "id": 9,
      "worksite": "/work/repo",
      "kind": "ticket",
      "number": 4,
      "title": "Show the queue",
      "state": "new",
      "parent": 1,
      "unread": 2,
      "unanswered": 1,
      "read_through": 0
    },
    {
      "id": 12,
      "worksite": "/work/repo",
      "kind": "direct",
      "agent": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "unread": 2,
      "unanswered": 1,
      "read_through": 0
    }
  ]
} satisfies ConversationsResponse;

export const channelSummary = {
  "text": "The next release is being put together.\n\nShall it wait for the banner?",
  "through": 20,
  "as_of": 1800000000000,
  "posts_since": 2
} satisfies ChannelSummary;

export const summaryOfAChannel = {
  "summary": {
    "text": "The next release is being put together.\n\nShall it wait for the banner?",
    "through": 20,
    "as_of": 1800000000000,
    "posts_since": 2
  }
} satisfies ChannelSummaryResponse;

export const noSummaryOfAChannel = {
  "summary": null
} satisfies ChannelSummaryResponse;

export const posts = {
  "conversation": {
    "id": 9,
    "worksite": "/work/repo",
    "kind": "ticket",
    "number": 4,
    "title": "Show the queue",
    "state": "new",
    "parent": 1,
    "unread": 2,
    "unanswered": 1,
    "read_through": 0
  },
  "posts": [
    {
      "id": 18,
      "number": 12,
      "author": {
        "kind": "human"
      },
      "at": 1800000000000,
      "text": "",
      "change": "filed",
      "receipts": [],
      "attachments": []
    },
    {
      "id": 21,
      "number": 14,
      "author": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "at": 1800000010000,
      "text": "Which order?",
      "change": null,
      "receipts": [
        {
          "agent": {
            "kind": "foreman",
            "agent_id": "ag_0000000000000001",
            "floor_id": "fl_0000000000000001"
          },
          "progress": "posted"
        },
        {
          "agent": {
            "kind": "foreman",
            "agent_id": "ag_0000000000000001",
            "floor_id": "fl_0000000000000001"
          },
          "progress": "taken",
          "at": 1800000020000
        },
        {
          "agent": {
            "kind": "foreman",
            "agent_id": "ag_0000000000000001",
            "floor_id": "fl_0000000000000001"
          },
          "progress": "answered",
          "at": 1800000020000,
          "by": 15
        }
      ],
      "attachments": [
        {
          "id": "at_0000000000000001",
          "name": "the board.png",
          "type": "image/png",
          "size": 34512,
          "removed_at": null
        },
        {
          "id": "at_0000000000000001",
          "name": "the board.png",
          "type": "image/png",
          "size": 34512,
          "removed_at": 1800000030000
        }
      ]
    },
    {
      "id": 22,
      "number": 15,
      "author": {
        "kind": "human"
      },
      "at": 1800000040000,
      "text": "Comments 1 and 2 on W12.",
      "change": null,
      "receipts": [],
      "attachments": [],
      "comments": {
        "walkthrough": 12,
        "comments": [
          1,
          2
        ]
      }
    },
    {
      "id": 23,
      "number": 16,
      "author": {
        "kind": "human"
      },
      "at": 1800000050000,
      "text": "Comment 3 on O7.",
      "change": null,
      "receipts": [],
      "attachments": [],
      "text_comments": {
        "text": 7,
        "comments": [
          3
        ]
      }
    }
  ],
  "older": false
} satisfies PostsResponse;

export const openChannel = {
  "worksite": "/work/repo",
  "name": "release",
  "description": "What ships, and when"
} satisfies OpenChannel;

export const editChannel = {
  "archived": true,
  "name": "releases",
  "description": "What ships, and when"
} satisfies EditChannel;

export const writePost = {
  "text": "By rank.",
  "key": "a-key-of-its-own",
  "mentions": [
    "ag_0000000000000002"
  ],
  "attachments": [
    "at_0000000000000001"
  ]
} satisfies WritePost;

export const attachment = {
  "id": "at_0000000000000001",
  "name": "the board.png",
  "type": "image/png",
  "size": 34512,
  "removed_at": null
} satisfies Attachment;

export const attachmentTypes = {
  "application/octet-stream": true,
  "application/pdf": true,
  "image/gif": true,
  "image/jpeg": true,
  "image/png": true,
  "image/webp": true,
  "text/plain": true,
} satisfies Record<AttachmentType, true>;

export const markRead = {
  "through": 21
} satisfies MarkRead;

export const agents = [
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "starting",
    "line": null,
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "idle",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "working",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "done",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "blocked",
    "on": "sign_in",
    "line": "Sign in again",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "failed",
    "line": "Sign in again",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "unknown",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "ended",
    "why": "The program ended by itself",
    "again": null,
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "ended",
    "why": "The program ended by itself",
    "again": {
      "tries": 3,
      "at": 7
    },
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "stopped",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "closed",
    "note": "Its working copy was removed",
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "closed",
    "note": null,
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  {
    "person": {
      "kind": "foreman",
      "agent_id": "ag_0000000000000001",
      "floor_id": "fl_0000000000000001"
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "idle",
    "since": null,
    "holds": [],
    "copy": null,
    "level": null,
    "checking": null,
    "outdated": false
  }
] satisfies Agent[];

export const agentsForms = {
  blocked: true,
  closed: true,
  done: true,
  ended: true,
  failed: true,
  idle: true,
  starting: true,
  stopped: true,
  unknown: true,
  working: true,
} satisfies Record<Agent["state"], true>;

export const waiting = {
  "blueprints": [
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "declined"
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "not_settled"
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "check_failed",
        "why": "The engine did not answer in time"
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "not_checked",
        "what": [
          {
            "criterion": "It prints on paper",
            "missing": "A printer"
          }
        ]
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "change_asked",
        "change": {
          "reason": "The ticket changed",
          "goals": null,
          "criteria": [
            "The oldest ticket is on top"
          ],
          "later_steps": [
            {
              "kind": "research",
              "goal": "Find out who reads it",
              "criteria": []
            }
          ]
        }
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    }
  ],
  "agents": [
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "blocked",
      "on": "sign_in",
      "line": "Sign in again",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    }
  ]
} satisfies WaitingResponse;

export const blueprints = [
  {
    "id": 6,
    "worksite": "/work/repo",
    "operator": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "goals": [
      "The board shows what comes next"
    ],
    "tickets": [
      4
    ],
    "steps": [
      {
        "kind": "research",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "unchecked"
        }
      },
      {
        "kind": "design",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "passed"
        }
      },
      {
        "kind": "spec",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "approved",
          "by": "person",
          "text": "Good enough"
        }
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": "The board reads the ranks",
        "looks": 2,
        "look_due": false,
        "seen": {
          "tree": "a1b2c3d",
          "whole": true,
          "criteria": [
            {
              "words": "The first ticket is on top",
              "look": 1
            }
          ],
          "goals": []
        },
        "items": [
          {
            "id": "B1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "reproduced",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "open"
          },
          {
            "id": "B2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "read",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "fixed",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "B3",
            "text": "It breaks on an empty queue.",
            "criterion": "An empty queue shows nothing",
            "evidence": null,
            "remark": "It still does",
            "state": "resolved"
          },
          {
            "id": "S1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "declined",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "S2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "accepted"
          }
        ],
        "checks": [
          {
            "number": 1,
            "used": [],
            "started_at": null,
            "ended_at": null,
            "limit_ms": null
          },
          {
            "number": 2,
            "used": [
              {
                "model": "a-model",
                "input": 12000,
                "output": 1300,
                "cache_read": 240000,
                "cache_write": 8000
              }
            ],
            "started_at": 1800000000000,
            "ended_at": 1800000060000,
            "limit_ms": 3600000
          }
        ],
        "ended": null
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": null
      }
    ],
    "stage": "held",
    "hold": 3,
    "because": {
      "kind": "declined"
    },
    "count": 3,
    "created_at": 1800000000000,
    "updated_at": 1800000060000
  },
  {
    "id": 6,
    "worksite": "/work/repo",
    "operator": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "goals": [
      "The board shows what comes next"
    ],
    "tickets": [
      4
    ],
    "steps": [
      {
        "kind": "research",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "unchecked"
        }
      },
      {
        "kind": "design",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "passed"
        }
      },
      {
        "kind": "spec",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "approved",
          "by": "person",
          "text": "Good enough"
        }
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": "The board reads the ranks",
        "looks": 2,
        "look_due": false,
        "seen": {
          "tree": "a1b2c3d",
          "whole": true,
          "criteria": [
            {
              "words": "The first ticket is on top",
              "look": 1
            }
          ],
          "goals": []
        },
        "items": [
          {
            "id": "B1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "reproduced",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "open"
          },
          {
            "id": "B2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "read",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "fixed",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "B3",
            "text": "It breaks on an empty queue.",
            "criterion": "An empty queue shows nothing",
            "evidence": null,
            "remark": "It still does",
            "state": "resolved"
          },
          {
            "id": "S1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "declined",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "S2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "accepted"
          }
        ],
        "checks": [
          {
            "number": 1,
            "used": [],
            "started_at": null,
            "ended_at": null,
            "limit_ms": null
          },
          {
            "number": 2,
            "used": [
              {
                "model": "a-model",
                "input": 12000,
                "output": 1300,
                "cache_read": 240000,
                "cache_write": 8000
              }
            ],
            "started_at": 1800000000000,
            "ended_at": 1800000060000,
            "limit_ms": 3600000
          }
        ],
        "ended": null
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": null
      }
    ],
    "stage": "working",
    "count": 3,
    "created_at": 1800000000000,
    "updated_at": 1800000060000
  },
  {
    "id": 6,
    "worksite": "/work/repo",
    "operator": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "goals": [
      "The board shows what comes next"
    ],
    "tickets": [
      4
    ],
    "steps": [
      {
        "kind": "research",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "unchecked"
        }
      },
      {
        "kind": "design",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "passed"
        }
      },
      {
        "kind": "spec",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "approved",
          "by": "person",
          "text": "Good enough"
        }
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": "The board reads the ranks",
        "looks": 2,
        "look_due": false,
        "seen": {
          "tree": "a1b2c3d",
          "whole": true,
          "criteria": [
            {
              "words": "The first ticket is on top",
              "look": 1
            }
          ],
          "goals": []
        },
        "items": [
          {
            "id": "B1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "reproduced",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "open"
          },
          {
            "id": "B2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "read",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "fixed",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "B3",
            "text": "It breaks on an empty queue.",
            "criterion": "An empty queue shows nothing",
            "evidence": null,
            "remark": "It still does",
            "state": "resolved"
          },
          {
            "id": "S1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "declined",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "S2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "accepted"
          }
        ],
        "checks": [
          {
            "number": 1,
            "used": [],
            "started_at": null,
            "ended_at": null,
            "limit_ms": null
          },
          {
            "number": 2,
            "used": [
              {
                "model": "a-model",
                "input": 12000,
                "output": 1300,
                "cache_read": 240000,
                "cache_write": 8000
              }
            ],
            "started_at": 1800000000000,
            "ended_at": 1800000060000,
            "limit_ms": 3600000
          }
        ],
        "ended": null
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": null
      }
    ],
    "stage": "checking",
    "check": 3,
    "count": 3,
    "created_at": 1800000000000,
    "updated_at": 1800000060000
  },
  {
    "id": 6,
    "worksite": "/work/repo",
    "operator": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "goals": [
      "The board shows what comes next"
    ],
    "tickets": [
      4
    ],
    "steps": [
      {
        "kind": "research",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "unchecked"
        }
      },
      {
        "kind": "design",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "passed"
        }
      },
      {
        "kind": "spec",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "approved",
          "by": "person",
          "text": "Good enough"
        }
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": "The board reads the ranks",
        "looks": 2,
        "look_due": false,
        "seen": {
          "tree": "a1b2c3d",
          "whole": true,
          "criteria": [
            {
              "words": "The first ticket is on top",
              "look": 1
            }
          ],
          "goals": []
        },
        "items": [
          {
            "id": "B1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "reproduced",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "open"
          },
          {
            "id": "B2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "read",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "fixed",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "B3",
            "text": "It breaks on an empty queue.",
            "criterion": "An empty queue shows nothing",
            "evidence": null,
            "remark": "It still does",
            "state": "resolved"
          },
          {
            "id": "S1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "declined",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "S2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "accepted"
          }
        ],
        "checks": [
          {
            "number": 1,
            "used": [],
            "started_at": null,
            "ended_at": null,
            "limit_ms": null
          },
          {
            "number": 2,
            "used": [
              {
                "model": "a-model",
                "input": 12000,
                "output": 1300,
                "cache_read": 240000,
                "cache_write": 8000
              }
            ],
            "started_at": 1800000000000,
            "ended_at": 1800000060000,
            "limit_ms": 3600000
          }
        ],
        "ended": null
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": null
      }
    ],
    "stage": "finished",
    "count": 3,
    "created_at": 1800000000000,
    "updated_at": 1800000060000
  },
  {
    "id": 6,
    "worksite": "/work/repo",
    "operator": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "goals": [
      "The board shows what comes next"
    ],
    "tickets": [
      4
    ],
    "steps": [
      {
        "kind": "research",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "unchecked"
        }
      },
      {
        "kind": "design",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "passed"
        }
      },
      {
        "kind": "spec",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": {
          "how": "approved",
          "by": "person",
          "text": "Good enough"
        }
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": "The board reads the ranks",
        "looks": 2,
        "look_due": false,
        "seen": {
          "tree": "a1b2c3d",
          "whole": true,
          "criteria": [
            {
              "words": "The first ticket is on top",
              "look": 1
            }
          ],
          "goals": []
        },
        "items": [
          {
            "id": "B1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "reproduced",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "open"
          },
          {
            "id": "B2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": {
              "seen": "read",
              "how": "`cargo test empty_queue`"
            },
            "remark": "It still does",
            "state": "fixed",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "B3",
            "text": "It breaks on an empty queue.",
            "criterion": "An empty queue shows nothing",
            "evidence": null,
            "remark": "It still does",
            "state": "resolved"
          },
          {
            "id": "S1",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "declined",
            "answer": "It breaks on an empty queue."
          },
          {
            "id": "S2",
            "text": "It breaks on an empty queue.",
            "criterion": null,
            "evidence": null,
            "remark": "It still does",
            "state": "accepted"
          }
        ],
        "checks": [
          {
            "number": 1,
            "used": [],
            "started_at": null,
            "ended_at": null,
            "limit_ms": null
          },
          {
            "number": 2,
            "used": [
              {
                "model": "a-model",
                "input": 12000,
                "output": 1300,
                "cache_read": 240000,
                "cache_write": 8000
              }
            ],
            "started_at": 1800000000000,
            "ended_at": 1800000060000,
            "limit_ms": 3600000
          }
        ],
        "ended": null
      },
      {
        "kind": "build",
        "goal": "Show the queue in order",
        "criteria": [
          "The first ticket is on top"
        ],
        "result": null,
        "looks": 0,
        "look_due": true,
        "items": [],
        "checks": [],
        "ended": null
      }
    ],
    "stage": "stopped",
    "why": "Not needed any more",
    "count": 3,
    "created_at": 1800000000000,
    "updated_at": 1800000060000
  }
] satisfies Blueprint[];

export const blueprintsForms = {
  checking: true,
  finished: true,
  held: true,
  stopped: true,
  working: true,
} satisfies Record<Blueprint["stage"], true>;

export const heldBlueprints = {
  "blueprints": [
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "declined"
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "not_settled"
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "check_failed",
        "why": "The engine did not answer in time"
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "not_checked",
        "what": [
          {
            "criterion": "It prints on paper",
            "missing": "A printer"
          }
        ]
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    },
    {
      "id": 6,
      "worksite": "/work/repo",
      "operator": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "goals": [
        "The board shows what comes next"
      ],
      "tickets": [
        4
      ],
      "steps": [
        {
          "kind": "research",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "unchecked"
          }
        },
        {
          "kind": "design",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "passed"
          }
        },
        {
          "kind": "spec",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": {
            "how": "approved",
            "by": "person",
            "text": "Good enough"
          }
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": "The board reads the ranks",
          "looks": 2,
          "look_due": false,
          "seen": {
            "tree": "a1b2c3d",
            "whole": true,
            "criteria": [
              {
                "words": "The first ticket is on top",
                "look": 1
              }
            ],
            "goals": []
          },
          "items": [
            {
              "id": "B1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "reproduced",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "open"
            },
            {
              "id": "B2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": {
                "seen": "read",
                "how": "`cargo test empty_queue`"
              },
              "remark": "It still does",
              "state": "fixed",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "B3",
              "text": "It breaks on an empty queue.",
              "criterion": "An empty queue shows nothing",
              "evidence": null,
              "remark": "It still does",
              "state": "resolved"
            },
            {
              "id": "S1",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "declined",
              "answer": "It breaks on an empty queue."
            },
            {
              "id": "S2",
              "text": "It breaks on an empty queue.",
              "criterion": null,
              "evidence": null,
              "remark": "It still does",
              "state": "accepted"
            }
          ],
          "checks": [
            {
              "number": 1,
              "used": [],
              "started_at": null,
              "ended_at": null,
              "limit_ms": null
            },
            {
              "number": 2,
              "used": [
                {
                  "model": "a-model",
                  "input": 12000,
                  "output": 1300,
                  "cache_read": 240000,
                  "cache_write": 8000
                }
              ],
              "started_at": 1800000000000,
              "ended_at": 1800000060000,
              "limit_ms": 3600000
            }
          ],
          "ended": null
        },
        {
          "kind": "build",
          "goal": "Show the queue in order",
          "criteria": [
            "The first ticket is on top"
          ],
          "result": null,
          "looks": 0,
          "look_due": true,
          "items": [],
          "checks": [],
          "ended": null
        }
      ],
      "stage": "held",
      "hold": 3,
      "because": {
        "kind": "change_asked",
        "change": {
          "reason": "The ticket changed",
          "goals": null,
          "criteria": [
            "The oldest ticket is on top"
          ],
          "later_steps": [
            {
              "kind": "research",
              "goal": "Find out who reads it",
              "criteria": []
            }
          ]
        }
      },
      "count": 3,
      "created_at": 1800000000000,
      "updated_at": 1800000060000
    }
  ]
} satisfies BlueprintsResponse;

export const stepKinds = {
  build: true,
  design: true,
  research: true,
  spec: true,
} satisfies Record<StepKind, true>;

export const judges = {
  foreman: true,
  person: true,
} satisfies Record<Judge, true>;

export const blueprintActions = [
  {
    "action": "continue",
    "hold": 3,
    "text": "Leave it"
  },
  {
    "action": "approve",
    "hold": 3,
    "text": "Leave it"
  },
  {
    "action": "refuse",
    "hold": 3,
    "text": "Leave it"
  },
  {
    "action": "stop",
    "text": "Leave it"
  }
] satisfies ActOnBlueprint[];

export const blueprintActionsForms = {
  approve: true,
  continue: true,
  refuse: true,
  stop: true,
} satisfies Record<ActOnBlueprint["action"], true>;

export const waitsFor = {
  permission: true,
  question: true,
  sign_in: true,
  unsaid: true,
} satisfies Record<WaitsFor, true>;

export const agentList = {
  "agents": [
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "starting",
      "line": null,
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "idle",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "working",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "done",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "blocked",
      "on": "sign_in",
      "line": "Sign in again",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "failed",
      "line": "Sign in again",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "unknown",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "ended",
      "why": "The program ended by itself",
      "again": null,
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "ended",
      "why": "The program ended by itself",
      "again": {
        "tries": 3,
        "at": 7
      },
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "stopped",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "closed",
      "note": "Its working copy was removed",
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "closed",
      "note": null,
      "since": 1800000000000,
      "holds": [
        {
          "number": 5,
          "title": "Store the queue",
          "state": "closed",
          "closed_as": "merged"
        }
      ],
      "copy": {
        "path": "/work/copies/repo/kestrel",
        "branch": "job/kestrel"
      },
      "level": "high",
      "checking": 2,
      "outdated": true
    },
    {
      "person": {
        "kind": "foreman",
        "agent_id": "ag_0000000000000001",
        "floor_id": "fl_0000000000000001"
      },
      "worksite": "/work/repo",
      "conversation_id": 12,
      "state": "idle",
      "since": null,
      "holds": [],
      "copy": null,
      "level": null,
      "checking": null,
      "outdated": false
    }
  ]
} satisfies AgentsResponse;

export const startForeman = {
  "worksite": "/work/repo"
} satisfies StartForeman;

export const openJob = {
  "worksite": "/work/repo",
  "name": "kestrel",
  "level": "low"
} satisfies OpenJob;

export const agentTerminal = {
  "agent": {
    "person": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "worksite": "/work/repo",
    "conversation_id": 12,
    "state": "starting",
    "line": null,
    "since": 1800000000000,
    "holds": [
      {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      }
    ],
    "copy": {
      "path": "/work/copies/repo/kestrel",
      "branch": "job/kestrel"
    },
    "level": "high",
    "checking": 2,
    "outdated": true
  },
  "session": "run_0000000000000001",
  "socket": "/run/core.sock"
} satisfies AgentTerminal;

export const screen = {
  "text": "> _"
} satisfies Screen;

export const terminalKeys = {
  down: true,
  enter: true,
  escape: true,
  left: true,
  right: true,
  up: true,
} satisfies Record<TerminalKey, true>;

export const pressKey = {
  "key": "escape"
} satisfies PressKey;

export const transcript = [
  {
    "at": 1800000000000,
    "kind": "told",
    "text": "Ready when you are."
  },
  {
    "at": 1800000000000,
    "kind": "said",
    "text": "Ready when you are."
  },
  {
    "at": 1800000000000,
    "kind": "thought",
    "text": "Ready when you are."
  },
  {
    "at": 1800000000000,
    "kind": "called",
    "call": "call-1",
    "tool": "bash",
    "arguments": {
      "command": "git status"
    }
  },
  {
    "at": 1800000000000,
    "kind": "returned",
    "call": "call-1",
    "text": "Ready when you are.",
    "failed": false
  },
  {
    "at": 1800000000000,
    "kind": "shortened",
    "summary": "Ready when you are."
  },
  {
    "at": 1800000000000,
    "kind": "failed",
    "text": "Ready when you are."
  }
] satisfies TranscriptEntry[];

export const transcriptForms = {
  called: true,
  failed: true,
  returned: true,
  said: true,
  shortened: true,
  thought: true,
  told: true,
} satisfies Record<TranscriptEntry["kind"], true>;

export const transcriptPage = {
  "entries": [
    {
      "at": 1800000000000,
      "kind": "told",
      "text": "Ready when you are."
    },
    {
      "at": 1800000000000,
      "kind": "said",
      "text": "Ready when you are."
    },
    {
      "at": 1800000000000,
      "kind": "thought",
      "text": "Ready when you are."
    },
    {
      "at": 1800000000000,
      "kind": "called",
      "call": "call-1",
      "tool": "bash",
      "arguments": {
        "command": "git status"
      }
    },
    {
      "at": 1800000000000,
      "kind": "returned",
      "call": "call-1",
      "text": "Ready when you are.",
      "failed": false
    },
    {
      "at": 1800000000000,
      "kind": "shortened",
      "summary": "Ready when you are."
    },
    {
      "at": 1800000000000,
      "kind": "failed",
      "text": "Ready when you are."
    }
  ],
  "next": "1a2b.4096",
  "fresh": true
} satisfies TranscriptResponse;

export const checkAccount = {
  "calls": 5,
  "longest": [
    {
      "tool": "shell",
      "about": "cargo test --workspace",
      "is_command": true,
      "calls": 2,
      "ms": 1800000,
      "beside_others": true
    },
    {
      "tool": "read",
      "about": "src/sum.rs",
      "is_command": false,
      "calls": 1,
      "ms": 400,
      "beside_others": true
    }
  ],
  "tools": [
    {
      "tool": "shell",
      "calls": 2,
      "ms": 1800000
    },
    {
      "tool": "read",
      "calls": 1,
      "ms": 400
    }
  ],
  "unanswered": [
    {
      "tool": "shell",
      "about": "make lint",
      "is_command": true,
      "before_end_ms": 720000
    },
    {
      "tool": "shell",
      "about": "ls",
      "is_command": true,
      "before_end_ms": null
    }
  ],
  "overlaps": true
} satisfies CheckAccount;

export const changes = [
  {
    "id": 41,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "ticket_filed",
    "number": 4
  },
  {
    "id": 42,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "ticket_moved",
    "number": 4,
    "state": "ready"
  },
  {
    "id": 43,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "ticket_edited",
    "number": 4
  },
  {
    "id": 44,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "ticket_assigned",
    "number": 4,
    "job_id": "jb_0000000000000001"
  },
  {
    "id": 45,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "ticket_assigned",
    "number": 4,
    "job_id": null
  },
  {
    "id": 46,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "scratchpad_changed",
    "entry": 3
  },
  {
    "id": 47,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "worksite_added"
  },
  {
    "id": 48,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "worksite_changed"
  },
  {
    "id": 49,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "posted",
    "conversation_id": 1,
    "post_id": 20
  },
  {
    "id": 50,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "posted",
    "conversation_id": 9,
    "post_id": 21,
    "ticket": 4
  },
  {
    "id": 51,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "channel_changed",
    "conversation_id": 1
  },
  {
    "id": 52,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "read",
    "conversation_id": 1
  },
  {
    "id": 53,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "receipt",
    "conversation_id": 9,
    "post_id": 21
  },
  {
    "id": 54,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "agent_changed",
    "agent_id": "ag_0000000000000002"
  },
  {
    "id": 55,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "blueprint_changed",
    "blueprint_id": 6
  },
  {
    "id": 56,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "summary_changed",
    "conversation_id": 1
  },
  {
    "id": 57,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "routines_changed"
  },
  {
    "id": 58,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "walkthrough_changed",
    "number": 12,
    "ticket": 4
  },
  {
    "id": 59,
    "at": 1800000000000,
    "worksite": "/work/repo",
    "type": "outbox_changed",
    "number": 7,
    "ticket": 4
  }
] satisfies Change[];

export const changesForms = {
  agent_changed: true,
  blueprint_changed: true,
  channel_changed: true,
  outbox_changed: true,
  posted: true,
  read: true,
  receipt: true,
  routines_changed: true,
  scratchpad_changed: true,
  summary_changed: true,
  ticket_assigned: true,
  ticket_edited: true,
  ticket_filed: true,
  ticket_moved: true,
  walkthrough_changed: true,
  worksite_added: true,
  worksite_changed: true,
} satisfies Record<Change["type"], true>;

export const feedPosition = {
  "cursor": 41
} satisfies FeedPosition;

export const entries = {
  "entries": [
    {
      "id": 12,
      "floor_id": "fl_0000000000000001",
      "text": "Merge only on a green check",
      "standing_rule": true,
      "at": 1800000000000,
      "struck_at": null,
      "struck_reason": null
    },
    {
      "id": 12,
      "floor_id": "fl_0000000000000001",
      "text": "Merge only on a green check",
      "evidence": "\"always wait for green\"",
      "standing_rule": true,
      "at": 1800000000000,
      "struck_at": 1800000090000,
      "struck_reason": "CI does it now"
    }
  ],
  "more": 0
} satisfies EntriesResponse;

export const changeKinds = {
  changed: true,
  new: true,
  removed: true,
  unchanged: true,
} satisfies Record<ChangeKind, true>;

export const cuts = {
  binary: true,
  parts: true,
  too_large: true,
} satisfies Record<Cut, true>;

export const sides = {
  before: true,
  now: true,
} satisfies Record<Side, true>;

export const draws = {
  bars: true,
  lines: true,
} satisfies Record<Draw, true>;

export const fileTypes = {
  "image/gif": true,
  "image/jpeg": true,
  "image/png": true,
  "image/svg+xml": true,
  "image/webp": true,
  "text/plain": true,
} satisfies Record<FileType, true>;

export const things = [
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "code",
    "versions": [
      {
        "name": "Now",
        "file": "src/thumbs.py",
        "lines": "10-32",
        "points": {
          "A": "second"
        }
      }
    ]
  },
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "text",
    "versions": [
      {
        "name": "Now",
        "file": "log.txt",
        "points": {
          "A": "second"
        }
      }
    ]
  },
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "table",
    "versions": [
      {
        "name": "Now",
        "text": "visit,ms\nfirst,820\nsecond,31",
        "points": {
          "A": "second"
        }
      }
    ]
  },
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "chart",
    "draw": "bars",
    "versions": [
      {
        "name": "Now",
        "text": "visit,ms\nfirst,820\nsecond,31",
        "points": {
          "A": "second"
        }
      }
    ]
  },
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "diagram",
    "versions": [
      {
        "name": "Now",
        "text": "visit,ms\nfirst,820\nsecond,31",
        "points": {
          "A": "second"
        }
      }
    ]
  },
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "pictures",
    "versions": [
      {
        "name": "Now",
        "steps": [
          {
            "file": "now.png",
            "text": "The second visit"
          }
        ],
        "points": {
          "A": "second"
        }
      }
    ]
  },
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "link",
    "versions": [
      {
        "name": "Now",
        "url": "http://localhost:3000/",
        "points": {
          "A": "second"
        }
      }
    ]
  },
  {
    "name": "Time for one page",
    "from": "Run at 14:47",
    "kind": "page",
    "versions": [
      {
        "name": "Now",
        "file": "try.html",
        "points": {
          "A": "second"
        }
      }
    ]
  }
] satisfies Thing[];

export const thingsForms = {
  chart: true,
  code: true,
  diagram: true,
  link: true,
  page: true,
  pictures: true,
  table: true,
  text: true,
} satisfies Record<Thing["kind"], true>;

export const places = [
  {
    "on": "stop",
    "stop": 1
  },
  {
    "on": "thing",
    "stop": 1,
    "thing": 3,
    "version": 1,
    "at": {
      "first": {
        "words": "second",
        "number": 2
      },
      "last": {
        "words": "second",
        "number": 2
      }
    }
  },
  {
    "on": "file",
    "path": "src/thumbs.py",
    "stop": null,
    "at": {
      "first": {
        "side": "before",
        "number": 11
      },
      "last": {
        "side": "now",
        "number": 11
      }
    }
  },
  {
    "on": "comment",
    "number": 1
  }
] satisfies Place[];

export const placesForms = {
  comment: true,
  file: true,
  stop: true,
  thing: true,
} satisfies Record<Place["on"], true>;

export const walkthroughs = {
  "walkthroughs": [
    {
      "worksite": "/work/repo",
      "number": 12,
      "ticket": {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      },
      "title": "Thumbnails are made once",
      "author": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "at": 1800000000000,
      "newer": 14,
      "stop_count": 1,
      "sent": 3,
      "unsent": 1,
      "unread": 1,
      "read_through": 3
    }
  ],
  "more": false,
  "unread": 1
} satisfies WalkthroughsResponse;

export const walkthrough = {
  "walkthrough": {
    "worksite": "/work/repo",
    "number": 12,
    "ticket": {
      "number": 5,
      "title": "Store the queue",
      "state": "closed",
      "closed_as": "merged"
    },
    "title": "Thumbnails are made once",
    "author": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "at": 1800000000000,
    "newer": 14,
    "stop_count": 1,
    "sent": 3,
    "unsent": 1,
    "unread": 1,
    "read_through": 3
  },
  "shows": {
    "kind": "commits",
    "pulls": [
      "https://git.example/pulls/12"
    ],
    "from": "5555555555555555555555555555555555555555",
    "to": "7777777777777777777777777777777777777777"
  },
  "stops": [
    {
      "title": "The second visit is fast",
      "words": "(A) Now a thumbnail is kept.",
      "show": [
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "code",
          "versions": [
            {
              "name": "Now",
              "file": "src/thumbs.py",
              "lines": "10-32",
              "points": {
                "A": "second"
              }
            }
          ]
        },
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "text",
          "versions": [
            {
              "name": "Now",
              "file": "log.txt",
              "points": {
                "A": "second"
              }
            }
          ]
        },
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "table",
          "versions": [
            {
              "name": "Now",
              "text": "visit,ms\nfirst,820\nsecond,31",
              "points": {
                "A": "second"
              }
            }
          ]
        },
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "chart",
          "draw": "bars",
          "versions": [
            {
              "name": "Now",
              "text": "visit,ms\nfirst,820\nsecond,31",
              "points": {
                "A": "second"
              }
            }
          ]
        },
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "diagram",
          "versions": [
            {
              "name": "Now",
              "text": "visit,ms\nfirst,820\nsecond,31",
              "points": {
                "A": "second"
              }
            }
          ]
        },
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "pictures",
          "versions": [
            {
              "name": "Now",
              "steps": [
                {
                  "file": "now.png",
                  "text": "The second visit"
                }
              ],
              "points": {
                "A": "second"
              }
            }
          ]
        },
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "link",
          "versions": [
            {
              "name": "Now",
              "url": "http://localhost:3000/",
              "points": {
                "A": "second"
              }
            }
          ]
        },
        {
          "name": "Time for one page",
          "from": "Run at 14:47",
          "kind": "page",
          "versions": [
            {
              "name": "Now",
              "file": "try.html",
              "points": {
                "A": "second"
              }
            }
          ]
        }
      ]
    }
  ],
  "files": [
    {
      "name": "now.png",
      "type": "image/png",
      "size": 34512
    }
  ],
  "changes": [
    {
      "path": "src/thumbs.py",
      "was": null,
      "kind": "changed",
      "added": 1,
      "removed": 1,
      "cut": null,
      "stop": 1
    },
    {
      "path": "logo.png",
      "was": null,
      "kind": "new",
      "added": 1,
      "removed": 1,
      "cut": "binary",
      "stop": null
    }
  ],
  "comments": [
    {
      "number": 1,
      "author": {
        "kind": "human"
      },
      "place": {
        "on": "stop",
        "stop": 1
      },
      "label": "Stop 1",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": 1800000040000
    },
    {
      "number": 2,
      "author": {
        "kind": "human"
      },
      "place": {
        "on": "thing",
        "stop": 1,
        "thing": 3,
        "version": 1,
        "at": {
          "first": {
            "words": "second",
            "number": 2
          },
          "last": {
            "words": "second",
            "number": 2
          }
        }
      },
      "label": "Stop 1, \"Time for one page\", Now, row 2 \"second\"",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": 1800000040000
    },
    {
      "number": 3,
      "author": {
        "kind": "human"
      },
      "place": {
        "on": "file",
        "path": "src/thumbs.py",
        "stop": null,
        "at": {
          "first": {
            "side": "before",
            "number": 11
          },
          "last": {
            "side": "now",
            "number": 11
          }
        }
      },
      "label": "src/thumbs.py, removed line 11 to line 11",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": null
    },
    {
      "number": 4,
      "author": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "place": {
        "on": "comment",
        "number": 1
      },
      "label": "Answer to comment 1",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": 1800000040000
    }
  ]
} satisfies WalkthroughDetail;

export const diff = {
  "files": [
    {
      "path": "src/thumbs.py",
      "was": "src/pictures.py",
      "kind": "changed",
      "added": 1,
      "removed": 1,
      "cut": "parts",
      "parts": [
        {
          "now": 10,
          "before": 10,
          "lines": [
            " def key(picture):",
            "-    return name",
            "+    return sha256(picture)"
          ]
        }
      ]
    }
  ]
} satisfies DiffResponse;

export const comments = {
  "comments": [
    {
      "number": 1,
      "author": {
        "kind": "human"
      },
      "place": {
        "on": "stop",
        "stop": 1
      },
      "label": "Stop 1",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": 1800000040000
    },
    {
      "number": 2,
      "author": {
        "kind": "human"
      },
      "place": {
        "on": "thing",
        "stop": 1,
        "thing": 3,
        "version": 1,
        "at": {
          "first": {
            "words": "second",
            "number": 2
          },
          "last": {
            "words": "second",
            "number": 2
          }
        }
      },
      "label": "Stop 1, \"Time for one page\", Now, row 2 \"second\"",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": 1800000040000
    },
    {
      "number": 3,
      "author": {
        "kind": "human"
      },
      "place": {
        "on": "file",
        "path": "src/thumbs.py",
        "stop": null,
        "at": {
          "first": {
            "side": "before",
            "number": 11
          },
          "last": {
            "side": "now",
            "number": 11
          }
        }
      },
      "label": "src/thumbs.py, removed line 11 to line 11",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": null
    },
    {
      "number": 4,
      "author": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "place": {
        "on": "comment",
        "number": 1
      },
      "label": "Answer to comment 1",
      "text": "Is that with an empty disk cache?",
      "at": 1800000000000,
      "sent_at": 1800000040000
    }
  ]
} satisfies CommentsResponse;

export const keepComment = {
  "place": {
    "on": "stop",
    "stop": 1
  },
  "text": "Why not before?",
  "key": "k-1"
} satisfies KeepComment;

export const editComment = {
  "text": "Why not before the first visit?"
} satisfies EditComment;

export const readComments = {
  "through": 4
} satisfies ReadComments;

export const unsures = {
  cut_off: true,
  moved: true,
  no_answer: true,
  took_too_long: true,
} satisfies Record<Unsure, true>;

export const outboxStages = [
  {
    "state": "waiting"
  },
  {
    "state": "returned",
    "at": 1800000000000
  },
  {
    "state": "approved",
    "at": 1800000000000
  },
  {
    "state": "sending",
    "at": 1800000000000
  },
  {
    "state": "sent",
    "at": 1800000000000,
    "told": {
      "by": "person"
    }
  },
  {
    "state": "not_sent",
    "at": 1800000000000,
    "told": {
      "by": "command",
      "said": "Not Found (HTTP 404)"
    }
  },
  {
    "state": "unknown",
    "at": 1800000000000,
    "because": "took_too_long",
    "said": ""
  },
  {
    "state": "refused",
    "at": 1800000000000,
    "why": "We do not answer there."
  },
  {
    "state": "taken_back",
    "at": 1800000000000
  }
] satisfies OutboxStage[];

export const outboxStagesForms = {
  approved: true,
  not_sent: true,
  refused: true,
  returned: true,
  sending: true,
  sent: true,
  taken_back: true,
  unknown: true,
  waiting: true,
} satisfies Record<OutboxStage["state"], true>;

export const toldBy = [
  {
    "by": "person"
  },
  {
    "by": "command",
    "said": "https://git.example/pulls/63"
  }
] satisfies Told[];

export const toldByForms = {
  command: true,
  person: true,
} satisfies Record<Told["by"], true>;

export const textPlaces = [
  {
    "on": "text",
    "first": 1,
    "last": 1
  },
  {
    "on": "remark",
    "number": 1
  }
] satisfies TextPlace[];

export const textPlacesForms = {
  remark: true,
  text: true,
} satisfies Record<TextPlace["on"], true>;

export const outbox = {
  "texts": [
    {
      "worksite": "/work/repo",
      "number": 7,
      "ticket": {
        "number": 5,
        "title": "Store the queue",
        "state": "closed",
        "closed_as": "merged"
      },
      "title": "Review of pull request 63",
      "to": "Tomas Reed",
      "purpose": "This asks Tomas for one change before his work goes in.",
      "author": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "at": 1800000000000,
      "version_at": 1800000060000,
      "standing": {
        "version": 2,
        "approvals": 1,
        "stage": {
          "state": "approved",
          "at": 1800000120000
        }
      },
      "stop_within": 4200,
      "unsent": 0
    }
  ],
  "more": false,
  "waiting": 1
} satisfies OutboxResponse;

export const outboxDetail = {
  "text": {
    "worksite": "/work/repo",
    "number": 7,
    "ticket": {
      "number": 5,
      "title": "Store the queue",
      "state": "closed",
      "closed_as": "merged"
    },
    "title": "Review of pull request 63",
    "to": "Tomas Reed",
    "purpose": "This asks Tomas for one change before his work goes in.",
    "author": {
      "kind": "operator",
      "agent_id": "ag_0000000000000002",
      "floor_id": "fl_0000000000000001",
      "job": {
        "id": "jb_0000000000000001",
        "name": "kestrel"
      }
    },
    "at": 1800000000000,
    "version_at": 1800000060000,
    "standing": {
      "version": 2,
      "approvals": 1,
      "stage": {
        "state": "approved",
        "at": 1800000120000
      }
    },
    "stop_within": 4200,
    "unsent": 0
  },
  "versions": [
    {
      "number": 1,
      "author": {
        "kind": "operator",
        "agent_id": "ag_0000000000000002",
        "floor_id": "fl_0000000000000001",
        "job": {
          "id": "jb_0000000000000001",
          "name": "kestrel"
        }
      },
      "at": 1800000000000,
      "content": {
        "title": "Review of pull request 63",
        "to": "Tomas Reed",
        "context": "This asks Tomas for one change before his work goes in.",
        "text": "Thank you, this is the right way to do it.",
        "remarks": [
          {
            "path": "src/stock.ts",
            "side": "now",
            "first": 14,
            "last": 14,
            "commit": "5555555555555555555555555555555555555555",
            "code": [
              "+  return entry.count;"
            ],
            "text": "This breaks for a tea that was never there.",
            "answers": null
          },
          {
            "path": "src/page.ts",
            "side": "before",
            "first": 28,
            "last": 28,
            "commit": "7777777777777777777777777777777777777777",
            "code": [
              "-if (count < 5) warn();"
            ],
            "text": "Yes, as you say.",
            "answers": {
              "id": "T_1",
              "who": "Nora Lind",
              "text": "Was this right before?"
            }
          }
        ],
        "evidence": "The warehouse says so in #12.",
        "command": "send-review 63",
        "last_line": true
      }
    },
    {
      "number": 2,
      "author": {
        "kind": "human"
      },
      "at": 1800000000000,
      "content": {
        "title": "Review of pull request 63",
        "to": "Tomas Reed",
        "context": "This asks Tomas for one change before his work goes in.",
        "text": "Thank you.",
        "remarks": [
          {
            "path": "src/stock.ts",
            "side": "now",
            "first": 14,
            "last": 14,
            "commit": "5555555555555555555555555555555555555555",
            "code": [
              "+  return entry.count;"
            ],
            "text": "This breaks for a tea that was never there.",
            "answers": null
          },
          {
            "path": "src/page.ts",
            "side": "before",
            "first": 28,
            "last": 28,
            "commit": "7777777777777777777777777777777777777777",
            "code": [
              "-if (count < 5) warn();"
            ],
            "text": "Yes, as you say.",
            "answers": {
              "id": "T_1",
              "who": "Nora Lind",
              "text": "Was this right before?"
            }
          }
        ],
        "evidence": null,
        "command": "send-review 63",
        "last_line": true
      }
    }
  ],
  "comments": [
    {
      "number": 1,
      "version": 1,
      "place": {
        "on": "text",
        "first": 1,
        "last": 1
      },
      "label": "Version 1, line 1 \"Thank you, this is the right way to do it.\"",
      "text": "Shorter, please.",
      "at": 1800000030000,
      "sent_at": 1800000040000
    },
    {
      "number": 2,
      "version": 1,
      "place": {
        "on": "remark",
        "number": 1
      },
      "label": "Version 1, remark 1 at src/stock.ts, line 14",
      "text": "Shorter, please.",
      "at": 1800000030000,
      "sent_at": null
    }
  ]
} satisfies OutboxDetail;

export const keepTextComment = {
  "version": 1,
  "place": {
    "on": "remark",
    "number": 1
  },
  "text": "Shorter, please.",
  "key": "k-1"
} satisfies KeepTextComment;

export const actsOnText = [
  {
    "action": "approve",
    "version": 2,
    "approvals": 0
  },
  {
    "action": "stop"
  },
  {
    "action": "send_back"
  },
  {
    "action": "refuse",
    "why": "We do not answer there."
  },
  {
    "action": "settle",
    "approvals": 1,
    "was_sent": true
  },
  {
    "action": "edit",
    "on": 1,
    "text": "Thank you.",
    "remarks": [
      {
        "number": 2,
        "text": ""
      }
    ]
  }
] satisfies ActOnText[];

export const actsOnTextForms = {
  approve: true,
  edit: true,
  refuse: true,
  send_back: true,
  settle: true,
  stop: true,
} satisfies Record<ActOnText["action"], true>;
