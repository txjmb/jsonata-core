/* Built-in examples for the playground. The sample data is original to this
 * project: a small bookshop's orders. */
'use strict';

const BOOKSHOP = {
  shop: 'Cedar & Ink Books',
  currency: 'EUR',
  orders: [
    {
      id: 'A-1001', date: '2026-03-02T09:15:00Z', status: 'shipped',
      customer: { name: 'Ines Duarte', country: 'PT', member: true },
      items: [
        { sku: 'BK-201', title: 'The Salt Road', category: 'fiction', price: 14.5, quantity: 1 },
        { sku: 'BK-318', title: 'Practical Bread', category: 'cooking', price: 22, quantity: 2 },
      ],
    },
    {
      id: 'A-1002', date: '2026-03-04T17:40:00Z', status: 'pending',
      customer: { name: 'Tomasz Wierzba', country: 'PL', member: false },
      items: [
        { sku: 'BK-117', title: 'Maps of Small Islands', category: 'travel', price: 18.25, quantity: 1 },
      ],
    },
    {
      id: 'A-1003', date: '2026-03-05T11:05:00Z', status: 'shipped',
      customer: { name: 'Ama Owusu', country: 'GH', member: true },
      items: [
        { sku: 'BK-201', title: 'The Salt Road', category: 'fiction', price: 14.5, quantity: 3 },
        { sku: 'BK-404', title: 'Quiet Algorithms', category: 'computing', price: 39.9, quantity: 1 },
        { sku: 'BK-318', title: 'Practical Bread', category: 'cooking', price: 22, quantity: 1 },
      ],
    },
    {
      id: 'A-1004', date: '2026-03-07T08:30:00Z', status: 'cancelled',
      customer: { name: 'Lena Brandt', country: 'DE', member: false },
      items: [
        { sku: 'BK-404', title: 'Quiet Algorithms', category: 'computing', price: 39.9, quantity: 2 },
      ],
    },
  ],
};

/* A deterministic larger input, to give the benchmark something to chew. */
function generatedOrders(count) {
  const categories = ['fiction', 'cooking', 'travel', 'computing', 'poetry', 'history'];
  const statuses = ['shipped', 'pending', 'shipped', 'cancelled', 'shipped'];
  const countries = ['PT', 'PL', 'GH', 'DE', 'JP', 'BR', 'CA', 'IN'];
  let seed = 42;
  const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
  const orders = [];
  for (let i = 0; i < count; i++) {
    const items = [];
    const n = 1 + Math.floor(rnd() * 4);
    for (let j = 0; j < n; j++) {
      items.push({
        sku: `BK-${100 + Math.floor(rnd() * 400)}`,
        category: categories[Math.floor(rnd() * categories.length)],
        price: Math.round(rnd() * 5000) / 100,
        quantity: 1 + Math.floor(rnd() * 3),
      });
    }
    orders.push({
      id: `G-${10000 + i}`,
      status: statuses[Math.floor(rnd() * statuses.length)],
      customer: { id: Math.floor(rnd() * 800), country: countries[Math.floor(rnd() * countries.length)] },
      items,
    });
  }
  return { orders };
}

const json = (v) => JSON.stringify(v, null, 2);

const EXAMPLES = [
  {
    name: 'Revenue from shipped orders',
    input: () => json(BOOKSHOP),
    expression: '$sum(orders[status = "shipped"].items.(price * quantity))',
  },
  {
    name: 'Reshape each order',
    input: () => json(BOOKSHOP),
    expression: `orders.{
  "order": id,
  "customer": customer.name,
  "books": $count(items),
  "total": $round($sum(items.(price * quantity)), 2)
}`,
  },
  {
    name: 'Group sales by category',
    input: () => json(BOOKSHOP),
    expression: 'orders[status != "cancelled"].items{ category: $sum($.(price * quantity)) }',
  },
  {
    name: 'Sort and filter',
    input: () => json(BOOKSHOP),
    expression: 'orders[customer.member]^(>date).{ "id": id, "date": $substringBefore(date, "T") }',
  },
  {
    name: 'Functions and variables',
    input: () => json(BOOKSHOP),
    expression: `(
  $total := function($o) { $sum($o.items.(price * quantity)) };
  $big := orders[$total($) > 50];
  {
    "bigOrders": $big.id,
    "average": $round($average(orders.$total($)), 2),
    "titles": $distinct(orders.items.title) ~> $sort()
  }
)`,
  },
  {
    name: 'Dates',
    input: () => json(BOOKSHOP),
    expression: 'orders.{ "id": id, "weekday": $fromMillis($toMillis(date), "[FNn], [D1o] [MNn]") }',
  },
  {
    name: 'Strings and regex',
    input: () => json(BOOKSHOP),
    expression: `$distinct(orders.items.title)[$contains($, /^[A-Q]/)].{
  "title": $,
  "slug": $lowercase($replace($, /[^A-Za-z]+/, "-"))
}`,
  },
  {
    name: 'Benchmark: 5,000 orders',
    input: () => json(generatedOrders(5000)),
    expression: `orders[status = "shipped"]{
  customer.country: {
    "orders": $count(id),
    "revenue": $round($sum(items.(price * quantity)), 2)
  }
}`,
  },
];
