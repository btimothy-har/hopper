import { deliveryDay } from "./day";

test("a morning order arrives the next day", () => {
  expect(deliveryDay(at("Thu 10:00"))).toEqual(day("Fri"));
});

test("nothing arrives on a weekend", () => {
  expect(deliveryDay(at("Fri 10:00"))).toEqual(day("Mon"));
});
