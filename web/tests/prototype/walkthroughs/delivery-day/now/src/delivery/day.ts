const LAST_HOUR = 14;

/** The day a parcel arrives that is ordered now. */
export function deliveryDay(now: Date) {
  const day = new Date(now);
  if (now.getHours() >= LAST_HOUR) addDay(day);
  addDay(day);
  while (isWeekend(day)) addDay(day);
  return day;
}

const addDay = (day: Date) => day.setDate(day.getDate() + 1);
const isWeekend = (day: Date) => day.getDay() === 0 || day.getDay() === 6;
