/** A small page that an agent made for one stop: two buyers and one packet, by the same rules as the made-up code. */
export const TRY_THE_HOLD = `
<style>
  .top, .buyers, .clock { display: flex; gap: .6em; align-items: center; }
  .top { justify-content: space-between; flex-wrap: wrap; }
  .shelf { margin: .9em 0; padding: .7em .8em; border: 1px solid var(--border); border-radius: .5em; }
  .shelf p { margin: 0; display: flex; justify-content: space-between; gap: 1em; }
  .bar { height: .5em; margin-top: .5em; border-radius: 1em; background: var(--hover); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--accent); transition: width .3s; }
  .buyers { align-items: stretch; }
  .buyer { flex: 1; min-width: 0; padding: .8em; border: 1px solid var(--border); border-radius: .5em; }
  .buyer p { min-height: 3em; margin: .3em 0 .5em; }
  .buyer button { width: 100%; }
  .good { color: var(--good); font-weight: 600; }
  .bad { color: var(--bad); font-weight: 600; }
  .clock { margin-top: .9em; }
  .clock strong { margin-right: auto; font-variant-numeric: tabular-nums; }
</style>
<div class="top">
  <div>
    <button data-rule="before">Before</button>
    <button data-rule="now">Now</button>
  </div>
  <button id="again">Start again</button>
</div>
<div class="shelf">
  <p><span id="stock"></span><span id="held"></span></p>
  <div class="bar"><i id="left"></i></div>
</div>
<div class="buyers">
  <div class="buyer"><strong>Ana</strong><p id="ana" role="status"></p><button data-who="ana"></button></div>
  <div class="buyer"><strong>Ben</strong><p id="ben" role="status"></p><button data-who="ben"></button></div>
</div>
<div class="clock"><strong id="time"></strong><button id="later">5 minutes later</button></div>
<script>
  const HOLD = 15;
  const names = { ana: "Ana", ben: "Ben" };
  const by = (id) => document.getElementById(id);
  let rule = "now";
  let now, stock, hold, people;

  function start() {
    now = 0;
    stock = 1;
    hold = null;
    people = { ana: { at: "away", says: "" }, ben: { at: "away", says: "" } };
    draw();
  }
  const held = () => (hold && hold.ends > now ? hold : null);

  function open(who) {
    const other = held() && held().who !== who;
    if (stock < 1 || (rule === "now" && other)) {
      people[who] = { at: "away", says: "Sold out", look: "bad" };
      return;
    }
    if (rule === "now") hold = { who, ends: now + HOLD };
    people[who] = { at: "paying", says: rule === "now" ? "Kept for " + names[who] : "Sees 1 left" };
  }
  function pay(who) {
    if (rule === "now" && (!held() || held().who !== who)) {
      people[who] = { at: "away", says: "Too late. Nothing is charged", look: "bad" };
      return;
    }
    hold = null;
    stock -= 1;
    people[who] = stock < 0
      ? { at: "done", says: "Paid, and there is no tea", look: "bad" }
      : { at: "done", says: "Paid, gets the tea", look: "good" };
  }
  function draw() {
    for (const one of document.querySelectorAll("[data-rule]")) {
      one.setAttribute("aria-pressed", String(one.dataset.rule === rule));
    }
    const on = held();
    by("stock").textContent = stock === 1 ? "1 packet" : stock === 0 ? "No packet left" : "1 packet sold twice";
    by("stock").className = stock < 0 ? "bad" : "";
    by("held").textContent = on ? names[on.who] + ", " + (on.ends - now) + " min" : "";
    by("left").style.width = on ? ((on.ends - now) / HOLD) * 100 + "%" : "0";
    by("time").textContent = new Date(0, 0, 1, 10, now).toTimeString().slice(0, 5);
    for (const button of document.querySelectorAll("[data-who]")) {
      const { at, says, look } = people[button.dataset.who];
      by(button.dataset.who).textContent = says;
      by(button.dataset.who).className = look || "";
      button.textContent = at === "paying" ? "Pay" : at === "done" ? "Done" : "Open Pay";
      button.disabled = at === "done";
    }
  }
  document.addEventListener("click", (event) => {
    const button = event.target.closest("button");
    if (!button) return;
    const { who, rule: picked } = button.dataset;
    if (picked) { rule = picked; start(); return; }
    if (button.id === "again") { start(); return; }
    if (button.id === "later") now += 5;
    if (who) (people[who].at === "paying" ? pay : open)(who);
    draw();
  });
  start();
</script>`;
