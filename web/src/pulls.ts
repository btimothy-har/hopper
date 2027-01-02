/** What people call a pull request, made of its address: "PR #12". `null` for an address that is none. */
export function pullName(address: string): string | null {
  const path = URL.canParse(address) ? new URL(address).pathname : "";
  const number = /\/(?:pull|pulls|pull-requests|merge_requests)\/(\d+)(?:\/|$)/.exec(path)?.[1];
  return number ? `PR #${number}` : null;
}

/** The same, or else where the address leads. */
export const pullOrHost = (address: string): string =>
  pullName(address) ?? (URL.canParse(address) ? new URL(address).host : address);
