export function nightly() {
  db.sessions.deleteWhere({ endsAt: { before: Date.now() } });
  db.holds.deleteWhere({ endsAt: { before: Date.now() } });
  db.searches.deleteOlderThan({ days: 30 });
}
