-- Members who came at least once in a month.
select
  strftime('%Y-%m', visited_at) as month,
  count(*) as active
from visits
group by month
order by month;
