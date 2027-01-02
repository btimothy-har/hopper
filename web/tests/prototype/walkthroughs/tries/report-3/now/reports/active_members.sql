-- Members who came at least once in a month. Staff do not count, and a month is one of local time.
with local as (
  select
    v.member_id,
    strftime('%Y-%m', v.visited_at, '+1 hour') as month
  from visits v
  join members m on m.id = v.member_id
  where m.is_staff = 0
)
select
  month,
  count(distinct member_id) as active
from local
group by month
order by month;
