import { useLoaded } from "../ui/useLoaded";
import { useCountdown } from "../ui/useCountdown";
import { pay, startPaying } from "./pay";
import { TooLate } from "./TooLate";

export function PayPage({ order }: { order: Order }) {
  const held = useLoaded(() => startPaying(order));
  const left = useCountdown(held.endsAt);
  if (left === 0) return <TooLate order={order} />;

  return (
    <Form onSubmit={(card) => pay(order, card)}>
      <p class="held">Kept for you for {minutes(left)}</p>
      <Lines of={order} />
      <CardFields />
      <button>Pay {money(order.total)}</button>
    </Form>
  );
}
