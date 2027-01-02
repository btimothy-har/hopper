import type { ComponentChildren } from "preact";

// Drawn here, as an agent's screenshots and diagrams would come with a walkthrough. The shop's own pages keep their
// colours in the dark, as a screenshot does. The diagrams take the app's.

const INK = "#2f2a24";
const SOFT = "#85796a";
const LEAF = "#3f6b3f";

function ShopPage({ name, children }: { name: string; children: ComponentChildren }) {
  return (
    <svg viewBox="0 0 300 400" role="img" aria-label={name} font-family="Georgia, serif">
      <rect width="300" height="400" fill="#fbf7ef" />
      <rect width="300" height="44" fill="#e9dfcb" />
      <path d="M20 29c0-12 9-16 18-16 0 11-6 18-18 16z" fill={LEAF} />
      <text x="48" y="28" font-size="16" font-weight="700" fill={INK}>
        Tea shop
      </text>
      {children}
    </svg>
  );
}

const Letter = ({ x, y, children }: { x: number; y: number; children: string }) => (
  <g font-family="system-ui, sans-serif" data-mark={children}>
    <circle cx={x} cy={y} r="11" fill="#f4b860" stroke="#fff" stroke-width="2" />
    <text x={x} y={y + 4.5} font-size="13" font-weight="700" fill="#2b1d00" text-anchor="middle">
      {children}
    </text>
  </g>
);

const CardFields = ({ y }: { y: number }) => (
  <g font-size="12" fill={SOFT}>
    {["Card number", "Ends", "Code"].map((name, index) => {
      const x = index === 2 ? 156 : 20;
      const top = y + (index > 0 ? 58 : 0);
      return (
        <g key={name}>
          <text x={x} y={top}>
            {name}
          </text>
          <rect
            x={x}
            y={top + 7}
            width={index === 0 ? 260 : 124}
            height="30"
            rx="4"
            fill="#fff"
            stroke="#cdbfa6"
          />
        </g>
      );
    })}
  </g>
);

const ShopButton = ({ y, children }: { y: number; children: string }) => (
  <g>
    <rect x="20" y={y} width="260" height="42" rx="6" fill={LEAF} />
    <text x="150" y={y + 27} font-size="16" font-weight="700" fill="#fff" text-anchor="middle">
      {children}
    </text>
  </g>
);

const Order = ({ y }: { y: number }) => (
  <g font-size="14" fill={INK}>
    <text x="20" y={y}>
      Silver needle, 50 g
    </text>
    <text x="280" y={y} text-anchor="end">
      18.00
    </text>
    <path d={`M20 ${y + 13}h260`} stroke="#d9cdb6" />
    <text x="20" y={y + 34} font-weight="700">
      Total
    </text>
    <text x="280" y={y + 34} font-weight="700" text-anchor="end">
      18.00
    </text>
  </g>
);

export const PayBefore = () => (
  <ShopPage name="The pay page before: an order, the card's fields and a button that says Pay">
    <text x="20" y="80" font-size="21" font-weight="700" fill={INK}>
      Pay
    </text>
    <Order y={114} />
    <CardFields y={186} />
    <ShopButton y={306}>Pay</ShopButton>
  </ShopPage>
);

export const PayAfter = () => (
  <ShopPage name="The pay page now: it says how long the tea is kept, and the button has the amount">
    <text x="20" y="80" font-size="21" font-weight="700" fill={INK}>
      Pay
    </text>
    <rect x="20" y="96" width="260" height="36" rx="6" fill="#e4edd9" stroke="#a9c29a" />
    <text x="32" y="119" font-size="14" fill="#2d4f2d">
      Kept for you for 14 minutes
    </text>
    <Order y={164} />
    <CardFields y={232} />
    <ShopButton y={342}>Pay 18.00</ShopButton>
  </ShopPage>
);

const Product = ({
  children,
  tea = "Spring oolong",
  size = "100 g · 12.50",
}: {
  children?: ComponentChildren;
  tea?: string;
  size?: string;
}) => (
  <>
    <rect x="20" y="62" width="260" height="140" rx="6" fill="#dfe6d0" />
    <ellipse cx="150" cy="140" rx="62" ry="30" fill="#fff" />
    <ellipse cx="150" cy="133" rx="52" ry="20" fill="#c89a4b" />
    <path d="M211 128c26-4 26 28-4 24" fill="none" stroke="#fff" stroke-width="8" />
    <text x="20" y="234" font-size="20" font-weight="700" fill={INK}>
      {tea}
    </text>
    <text x="20" y="258" font-size="14" fill={SOFT}>
      {size}
    </text>
    {children}
  </>
);

/** Ben finds the last packet, in both versions: at 10:20 Ana's hold is over. */
export const BenBuys = () => (
  <ShopPage name="The product page for Ben: one packet left">
    <Product tea="Silver needle" size="50 g · 18.00">
      <text x="20" y="288" font-size="15" fill="#2d4f2d">
        1 packet left
      </text>
    </Product>
    <ShopButton y={314}>Put in the basket</ShopButton>
  </ShopPage>
);

const Said = ({ title, lines }: { title: string; lines: string[] }) => (
  <>
    <text x="20" y="92" font-size="21" font-weight="700" fill={INK}>
      {title}
    </text>
    {lines.map((line, index) => (
      <text key={line} x="20" y={126 + index * 23} font-size="15" fill={INK}>
        {line}
      </text>
    ))}
  </>
);

export const PaidForNothing = () => (
  <ShopPage name="Before: Ana is thanked for her payment">
    <Said title="Thank you" lines={["Paid 18.00.", "Your tea leaves today."]} />
  </ShopPage>
);

export const TooLate = () => (
  <ShopPage name="Now: Ana is told that it took too long and that nothing was charged">
    <Said
      title="That took a while"
      lines={["We kept your tea for 15 minutes.", "Nothing was charged."]}
    />
    <ShopButton y={178}>Back to the basket</ShopButton>
  </ShopPage>
);

export const ProductBefore = () => (
  <ShopPage name="The product page before: the tea, its price and a button">
    <Product />
    <ShopButton y={284}>Put in the basket</ShopButton>
  </ShopPage>
);

export const ProductAfter = () => (
  <ShopPage name="The product page now: under the price it says when the tea arrives">
    <Product>
      <text x="20" y="288" font-size="15" fill="#2d4f2d">
        With you on <tspan font-weight="700">Thursday 14 January</tspan>
      </text>
      <Letter x={282} y={264}>
        A
      </Letter>
    </Product>
    <ShopButton y={314}>Put in the basket</ShopButton>
  </ShopPage>
);

export const ReceiptMail = () => (
  <svg
    viewBox="0 0 300 372"
    role="img"
    aria-label="The mail: who it is from, the order's number, what was bought and the total"
    font-family="Georgia, serif"
  >
    <rect width="300" height="372" fill="#fff" />
    <g font-family="system-ui, sans-serif" font-size="12" fill="#66706f">
      <text x="20" y="28">
        From
      </text>
      <text x="74" y="28" fill={INK}>
        orders@tea-shop.example
      </text>
      <text x="20" y="48">
        Subject
      </text>
      <text x="74" y="48" fill={INK} font-weight="700">
        Your order 2081
      </text>
    </g>
    <path d="M0 64h300" stroke="#dcdcd6" />
    <text x="20" y="98" font-size="19" font-weight="700" fill={INK}>
      Thank you, Ana
    </text>
    <text x="20" y="121" font-size="13" fill={SOFT}>
      Paid by card on 12 January
    </text>
    <g font-size="14" fill={INK}>
      {[
        ["Spring oolong, 2 × 100 g", "25.00"],
        ["Silver needle, 50 g", "18.00"],
        ["Shipping", "4.00"],
      ].map(([name, price], index) => (
        <g key={name}>
          <text x="20" y={160 + index * 30}>
            {name}
          </text>
          <text x="280" y={160 + index * 30} text-anchor="end">
            {price}
          </text>
          <path d={`M20 ${170 + index * 30}h260`} stroke="#ece7dc" />
        </g>
      ))}
      <text x="20" y="254" font-weight="700">
        Total
      </text>
      <text x="280" y="254" font-weight="700" text-anchor="end">
        47.00
      </text>
    </g>
    <Letter x={222} y={249}>
      A
    </Letter>
    <text x="20" y="300" font-size="13" fill={SOFT}>
      Something wrong? Answer this mail.
    </text>
    <Letter x={246} y={296}>
      B
    </Letter>
    <rect y="332" width="300" height="40" fill="#f4efe4" />
    <text x="20" y="357" font-size="12" fill={SOFT}>
      Tea shop, 4 Mill Lane
    </text>
  </svg>
);

/** Two buyers, and time going down. */
function Lanes({ name, children }: { name: string; children: ComponentChildren }) {
  return (
    <svg class="walk-lines" viewBox="0 0 320 236" role="img" aria-label={name}>
      <g font-weight="700" font-size="14">
        <text x="62" y="18">
          Ana
        </text>
        <text x="200" y="18">
          Ben
        </text>
      </g>
      <path class="thin" d="M68 30v196M206 30v196" />
      {children}
    </svg>
  );
}

const At = ({
  y,
  time,
  who,
  text,
  look = "",
}: {
  y: number;
  time: string;
  who: "ana" | "ben";
  text: [string, string?];
  look?: string;
}) => {
  const x = who === "ana" ? 68 : 206;
  return (
    <g font-size="13">
      <text class="soft" x="2" y={y + 4.5} font-size="12">
        {time}
      </text>
      <circle class={`dot ${look}`} cx={x} cy={y} r="5.5" />
      <text x={x + 18} y={y + 4.5}>
        {text[0]}
      </text>
      {text[1] && (
        <text class={look || "soft"} x={x + 18} y={y + 21} font-weight="600">
          {text[1]}
        </text>
      )}
    </g>
  );
};

export const LastPacketBefore = () => (
  <Lanes name="Before: Ana and Ben both open the pay page with one packet left. Both pay, and Ana's order has no tea.">
    <At y={50} time="10:00" who="ana" text={["Opens Pay", "1 left"]} />
    <At y={94} time="10:01" who="ben" text={["Opens Pay", "1 left"]} />
    <At y={144} time="10:03" who="ben" text={["Pays", "Gets the tea"]} look="good" />
    <At y={194} time="10:04" who="ana" text={["Pays", "No tea left"]} look="bad" />
  </Lanes>
);

export const LastPacketNow = () => (
  <Lanes name="Now: the packet is kept for Ana while she pays. Ben sees that it is sold out.">
    <rect class="held" x="57" y="40" width="22" height="164" rx="11" />
    <At y={50} time="10:00" who="ana" text={["Opens Pay", "Kept for Ana"]} look="good" />
    <At y={94} time="10:01" who="ben" text={["Opens Pay", "Sold out"]} />
    <At y={194} time="10:04" who="ana" text={["Pays", "Gets the tea"]} look="good" />
  </Lanes>
);

const Box = ({ y, text, look = "" }: { y: number; text: string; look?: string }) => (
  <g>
    <rect class={`box ${look}`} x="10" y={y} width="160" height="38" rx="8" />
    <text x="90" y={y + 24} font-size="14" font-weight="600" text-anchor="middle">
      {text}
    </text>
  </g>
);

export const MailWay = () => (
  <svg
    class="walk-lines"
    viewBox="0 0 320 316"
    role="img"
    aria-label="Paid, then the receipt is kept, then the mail is sent. When that fails it is tried again, three times at most. After that the Foreman says so in the channel."
  >
    <Box y={6} text="Order paid" />
    <path class="arrow" d="M90 46v30m-5-6 5 6 5-6" />
    <Box y={80} text="Receipt kept" />
    <path class="arrow" d="M90 120v30m-5-6 5 6 5-6" />
    <Box y={154} text="Mail sent" look="good" />
    <path class="arrow" d="M172 164h54a10 10 0 0 1 0 20h-52m6-5-6 5 6 5" />
    <text x="180" y="150" font-size="13">
      Failed: again in
    </text>
    <text x="180" y="208" font-size="13">
      10 minutes
    </text>
    <path class="arrow bad" d="M90 194v64m-5-6 5 6 5-6" />
    <text class="bad" x="102" y="238" font-size="13" font-weight="600">
      Failed 3 times
    </text>
    <Box y={264} text="You hear of it" look="bad" />
  </svg>
);

const DAYS = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue"];

function Week({
  name,
  marks,
  way,
}: {
  name: string;
  marks: [day: number, top: string, look: string][];
  way: string;
}) {
  return (
    <svg class="walk-lines" viewBox="0 0 320 118" role="img" aria-label={name}>
      {DAYS.map((day, index) => {
        const mark = marks.find(([at]) => at === index);
        const weekend = index === 2 || index === 3;
        const look = mark?.[2] ?? (weekend ? "off" : "");
        return (
          <g key={day} text-anchor="middle">
            <rect class={`box ${look}`} x={4 + index * 52.5} y="42" width="48" height="36" rx="6" />
            <text x={28 + index * 52.5} y="65" font-size="14" font-weight={mark ? 700 : 400}>
              {day}
            </text>
            {mark && (
              <text class="soft" x={28 + index * 52.5} y="98" font-size="12">
                {mark[1]}
              </text>
            )}
          </g>
        );
      })}
      <path class="arrow" d={way} />
    </svg>
  );
}

export const WeekEarly = () => (
  <Week
    name="Ordered on Thursday at ten, it leaves on Thursday and arrives on Friday."
    marks={[
      [0, "10:00", "good"],
      [1, "arrives", "good"],
    ]}
    way="M28 38C36 14 72 14 80 36m-7-4 7 4 3-7"
  />
);

export const WeekLate = () => (
  <Week
    name="Ordered on Friday at three, the page says Monday. The parcel leaves on Monday and arrives on Tuesday."
    marks={[
      [1, "15:00", "good"],
      [4, "page says", "bad"],
      [5, "arrives", "good"],
    ]}
    way="M80 38C110 4 262 4 290 36m-8-2 8 2 1-8"
  />
);
