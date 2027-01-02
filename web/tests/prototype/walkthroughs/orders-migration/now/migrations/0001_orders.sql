create table orders (
  id        integer primary key,
  email     text not null,
  name      text not null,
  cents     integer not null,
  placed_at text not null
);
