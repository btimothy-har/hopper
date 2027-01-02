export function nightly() {
  db.sessions.deleteWhere({ endsAt: { before: Date.now() } });
  db.searches.deleteOlderThan({ days: 30 });
}
