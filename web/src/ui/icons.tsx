import type { ComponentChildren } from "preact";

function Icon({ children }: { children: ComponentChildren }) {
  return (
    <svg
      class="icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export const ChannelsIcon = () => (
  <Icon>
    <path d="M9.5 4 7.5 20M16.5 4l-2 16M4.5 9h16M3.5 15h16" />
  </Icon>
);

export const BoardIcon = () => (
  <Icon>
    <path d="M4 4h4.5v16H4zM9.8 4h4.5v10H9.8zM15.5 4H20v13h-4.5z" />
  </Icon>
);

export const AgentsIcon = () => (
  <Icon>
    <path d="M3 18h18M5 18v-3a7 7 0 0 1 14 0v3M10 12V5.5h4V12" />
  </Icon>
);

export const PlusIcon = () => (
  <Icon>
    <path d="M12 5v14M5 12h14" />
  </Icon>
);

/** A tray that something leaves. */
export const OutboxIcon = () => (
  <Icon>
    <path d="M4 13v6h16v-6M4 13h4.5l1.5 2.5h4l1.5-2.5H20M12 11.5V3.5M8.5 7 12 3.5 15.5 7" />
  </Icon>
);

export const BiggerIcon = () => (
  <Icon>
    <path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7" />
  </Icon>
);

export const SmallerIcon = () => (
  <Icon>
    <path d="M13 5v6h6M13 11l7-7M11 19v-6H5M11 13l-7 7" />
  </Icon>
);

/** Stops on a way. */
export const WalkthroughsIcon = () => (
  <Icon>
    <circle cx="6" cy="18" r="2.5" />
    <circle cx="18" cy="6" r="2.5" />
    <path d="M8.5 18H15a3 3 0 0 0 0-6H9a3 3 0 0 1 0-6h6.5" />
  </Icon>
);

export const SettingsIcon = () => (
  <Icon>
    <path d="M4 7h9M19 7h1M4 17h1M11 17h9" />
    <circle cx="16" cy="7" r="3" />
    <circle cx="8" cy="17" r="3" />
  </Icon>
);

export const SendIcon = () => (
  <Icon>
    <path d="M4 12 3.5 4.5 21 12 3.5 19.5zM4 12h8" />
  </Icon>
);

export const AttachIcon = () => (
  <Icon>
    <path d="m20 11.5-8.2 8.2a5 5 0 0 1-7-7L13 4.4a3.3 3.3 0 0 1 4.7 4.7l-8.2 8.2a1.7 1.7 0 0 1-2.4-2.4l7.6-7.5" />
  </Icon>
);

export const FileIcon = () => (
  <Icon>
    <path d="M13.5 3H6.5v18h11V7zM13.5 3v4h4" />
  </Icon>
);

export const BackIcon = () => (
  <Icon>
    <path d="m15 5-7 7 7 7" />
  </Icon>
);

export const FoldIcon = () => (
  <Icon>
    <path d="m6 9 6 6 6-6" />
  </Icon>
);

export const TicksIcon = ({ double }: { double: boolean }) => (
  <Icon>
    <path d={double ? "m2 12.5 4.5 4.5L16 7.5M11.5 16l1 1L22 7.5" : "m5 12.5 4.5 4.5L19 7.5"} />
  </Icon>
);
