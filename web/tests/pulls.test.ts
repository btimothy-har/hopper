import { describe, expect, test } from "vitest";
import { pullName, pullOrHost } from "../src/pulls";

describe("what a pull request is called", () => {
  test.each([
    ["https://git.example/a/b/pull/12", "PR #12"],
    ["https://git.example/a/b/pull/12/files?w=1#diff", "PR #12"],
    ["https://git.example/a/b/pulls/13/", "PR #13"],
    ["https://git.example/a/b/pull-requests/14", "PR #14"],
    ["https://git.example/a/b/-/merge_requests/15", "PR #15"],
  ])("%s", (address, name) => {
    expect(pullName(address)).toBe(name);
    expect(pullOrHost(address)).toBe(name);
  });

  test.each([
    ["https://git.example:8443/a/b/issues/12", "git.example:8443"],
    ["https://git.example/pull/new/12-hours", "git.example"],
    ["https://git.example/pull/12a", "git.example"],
    ["https://git.example/a?next=/pull/12", "git.example"],
    ["feature/pull/12", "feature/pull/12"],
  ])("%s is none", (address, instead) => {
    expect(pullName(address)).toBeNull();
    expect(pullOrHost(address)).toBe(instead);
  });
});
