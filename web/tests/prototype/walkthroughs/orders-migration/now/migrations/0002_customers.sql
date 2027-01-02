create table customers (
  id    integer primary key,
  email text not null unique,
  name  text not null
);

alter table orders add column customer_id integer references customers (id);
create index orders_by_customer on orders (customer_id, placed_at);
