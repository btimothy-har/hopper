/**
 * Stands in for the running shop, once on the code before the change and once on the code now. It has the shop's own
 * look, since Hopper does not dress a running app.
 */
export const payPage = (holds: boolean) => `<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Tea shop</title>
<style>
  * { box-sizing: border-box; }
  body { margin: 0; background: #fbf7ef; color: #2f2a24; font: 16px/1.4 Georgia, serif; }
  header { padding: 12px 20px; background: #e9dfcb; font-weight: 700; }
  main { max-width: 400px; margin: 0 auto; padding: 14px 20px 20px; }
  h1 { margin: 0 0 10px; font-size: 22px; }
  .row { display: flex; justify-content: space-between; margin: 0; padding: 6px 0; border-bottom: 1px solid #d9cdb6; }
  .total { border: 0; font-weight: 700; }
  label { display: block; margin-top: 8px; color: #6f6456; font-size: 14px; }
  input { width: 100%; height: 40px; padding: 0 10px; border: 1px solid #cdbfa6; border-radius: 4px;
    background: #fff; color: inherit; font: inherit; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  button { width: 100%; min-height: 46px; margin-top: 16px; border: 0; border-radius: 6px; background: #3f6b3f;
    color: #fff; font: 700 17px Georgia, serif; cursor: pointer; }
  .plain { min-height: 40px; margin-top: 4px; background: none; color: #3f6b3f; }
  .held { margin: 0 0 8px; padding: 8px 12px; border: 1px solid #a9c29a; border-radius: 6px; background: #e4edd9;
    color: #2d4f2d; font-size: 15px; }
  .wrong { margin: 10px 0 0; color: #a3243b; }
</style>
<header>Tea shop</header>
<main></main>
<script>
  const HOLDS = ${holds};
  const main = document.querySelector("main");
  let ends = 0;
  let declined = 0;

  const order = '<p class="row"><span>Silver needle, 50 g</span><span>18.00</span></p>' +
    '<p class="row total"><span>Total</span><span>18.00</span></p>';
  const pages = {
    basket: () => "<h1>Basket</h1>" + order + '<button data-to="pay">To payment</button>',
    pay: () => "<h1>Pay</h1>" + (HOLDS ? '<p class="held" role="status"></p>' : "") + order +
      '<label>Card number<input id="card" inputmode="numeric" autocomplete="off"></label>' +
      '<div class="pair"><label>Ends<input autocomplete="off"></label>' +
      '<label>Code<input autocomplete="off"></label></div>' +
      '<p class="wrong" role="alert" hidden></p>' +
      '<button id="pay">' + (HOLDS ? "Pay 18.00" : "Pay") + "</button>" +
      '<button class="plain" data-to="basket">Back to the basket</button>',
    paid: () => "<h1>Thank you</h1><p>Paid 18.00. Your tea leaves today.</p>" +
      '<button data-to="basket">Order again</button>',
    late: () => "<h1>That took a while</h1><p>We kept your tea for 15 minutes. Nothing was charged.</p>" +
      '<button data-to="basket">Back to the basket</button>',
  };
  function show(name) {
    if (name === "pay") {
      ends = Date.now() + 15 * 60000;
      declined = 0;
    }
    main.innerHTML = pages[name]();
    tick();
  }
  function tick() {
    const held = document.querySelector(".held");
    if (!held) return;
    const left = Math.ceil((ends - Date.now()) / 60000);
    if (left <= 0) show("late");
    else held.textContent = "Kept for you for " + left + (left === 1 ? " minute" : " minutes");
  }
  function pay() {
    const wrong = document.querySelector(".wrong");
    const card = document.getElementById("card").value.trim();
    wrong.hidden = false;
    if (!card) wrong.textContent = "Fill in the card number.";
    else if (!card.startsWith("4000")) show("paid");
    else wrong.textContent = ++declined < 2
      ? "Your card was declined. Try again."
      : "Declined twice. Would you rather pay by bank transfer?";
  }
  document.addEventListener("click", ({ target }) => {
    if (target.id === "pay") pay();
    if (target.dataset.to) show(target.dataset.to);
  });
  setInterval(tick, 1000);
  show("pay");
</script>`;
