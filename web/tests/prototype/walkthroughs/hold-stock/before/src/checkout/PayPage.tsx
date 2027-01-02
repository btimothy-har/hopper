import { useLoaded } from "../ui/useLoaded";
import { pay } from "./pay";

export function PayPage({ order }: { order: Order }) {
  return (
    <Form onSubmit={(card) => pay(order, card)}>
      <Lines of={order} />
      <CardFields />
      <button>Pay</button>
    </Form>
  );
}
