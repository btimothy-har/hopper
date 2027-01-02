-- Packets that somebody is paying for right now.
create table holds (
  order_id  integer not null references orders (id),
  tea_id    integer not null references teas (id),
  packets   integer not null check (packets > 0),
  ends_at   integer not null,
  primary key (order_id, tea_id)
);

create index holds_by_tea on holds (tea_id, ends_at);
