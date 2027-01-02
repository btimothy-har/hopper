import { deliveryDay } from "../delivery/day";
import { money } from "../ui/money";

export function ProductPage({ tea }: { tea: Tea }) {
  return (
    <main>
      <h1>{tea.name}</h1>
      <p>
        {tea.size} · {money(tea.price)}
      </p>
      <p class="arrives">
        With you on <strong>{longDay(deliveryDay(new Date()))}</strong>
      </p>
      <AddToBasket tea={tea} />
    </main>
  );
}
