# Examples

Each example runs independently after [installation](installation.md).
For a first query and an explanation of result shapes, see the [quick start](usage.md).

## Basic Queries

### Array Operations

```python
import jsonatapy

data = {
    "products": [
        {"name": "Widget", "price": 10.99, "inStock": True},
        {"name": "Gadget", "price": 24.99, "inStock": False},
        {"name": "Doohickey", "price": 5.99, "inStock": True}
    ]
}

# Filter array
result = jsonatapy.evaluate("products[inStock]", data)
# Returns: [{"name": "Widget", ...}, {"name": "Doohickey", ...}]

# Map array
result = jsonatapy.evaluate("products.name", data)
# Returns: ["Widget", "Gadget", "Doohickey"]

# Filter and map
result = jsonatapy.evaluate("products[price > 10].name", data)
assert result == ["Widget", "Gadget"]
```

## Data Transformation

### Object Construction

```python
import jsonatapy

data = {
    "firstName": "John",
    "lastName": "Doe",
    "age": 30
}

# Create new object structure
expression = '''
{
    "fullName": firstName & " " & lastName,
    "isAdult": age >= 18
}
'''

result = jsonatapy.evaluate(expression, data)
# Returns: {"fullName": "John Doe", "isAdult": true}
```

### Array Transformation

```python
import jsonatapy

data = {
    "orders": [
        {"id": 1, "total": 100, "items": 3},
        {"id": 2, "total": 250, "items": 5},
        {"id": 3, "total": 75, "items": 2}
    ]
}

# Transform array
expression = '''
orders.{
    "orderId": id,
    "averagePrice": $round(total / items, 2)
}
'''

result = jsonatapy.evaluate(expression, data)
assert result == [
    {"orderId": 1, "averagePrice": 33.33},
    {"orderId": 2, "averagePrice": 50},
    {"orderId": 3, "averagePrice": 37.5},
]
```

## Aggregation

### Built-in Aggregation Functions

```python
import jsonatapy

data = {
    "sales": [
        {"amount": 100, "region": "North"},
        {"amount": 200, "region": "South"},
        {"amount": 150, "region": "North"}
    ]
}

# Sum
total = jsonatapy.evaluate("$sum(sales.amount)", data)
# Returns: 450

# Average
avg = jsonatapy.evaluate("$average(sales.amount)", data)
# Returns: 150

# Max
max_sale = jsonatapy.evaluate("$max(sales.amount)", data)
# Returns: 200

# Count
count = jsonatapy.evaluate("$count(sales)", data)
# Returns: 3
```

### Grouping and Aggregation

```python
import jsonatapy

data = {
    "sales": [
        {"amount": 100, "region": "North"},
        {"amount": 200, "region": "South"},
        {"amount": 150, "region": "North"},
        {"amount": 180, "region": "South"}
    ]
}

# Group by region and sum
expression = '''
sales{
    region: $sum(amount)
}
'''

result = jsonatapy.evaluate(expression, data)
# Returns: {"North": 250, "South": 380}
```

## String Operations

### String Functions

```python
import jsonatapy

data = {
    "text": "Hello, World!"
}

# Uppercase
result = jsonatapy.evaluate("$uppercase(text)", data)
# Returns: "HELLO, WORLD!"

# Lowercase
result = jsonatapy.evaluate("$lowercase(text)", data)
# Returns: "hello, world!"

# Substring
result = jsonatapy.evaluate("$substring(text, 0, 5)", data)
# Returns: "Hello"

# Contains
result = jsonatapy.evaluate("$contains(text, 'World')", data)
# Returns: true

# String concatenation
result = jsonatapy.evaluate("text & ' How are you?'", data)
# Returns: "Hello, World! How are you?"
```

## Advanced Features

### Higher-Order Functions

```python
import jsonatapy

data = {
    "numbers": [1, 2, 3, 4, 5]
}

# Map with lambda
result = jsonatapy.evaluate(
    "$map(numbers, function($v) { $v * 2 })",
    data
)
# Returns: [2, 4, 6, 8, 10]

# Filter with lambda
result = jsonatapy.evaluate(
    "$filter(numbers, function($v) { $v > 2 })",
    data
)
# Returns: [3, 4, 5]

# Reduce with lambda
result = jsonatapy.evaluate(
    "$reduce(numbers, function($acc, $v) { $acc + $v }, 0)",
    data
)
# Returns: 15
```

### Conditional Expressions

```python
import jsonatapy

data = {
    "temperature": 25,
    "unit": "C"
}

# Ternary operator
expression = 'temperature > 30 ? "Hot" : "Comfortable"'
result = jsonatapy.evaluate(expression, data)
# Returns: "Comfortable"

# Nested conditionals
expression = '''
temperature > 30 ? "Hot" :
temperature > 20 ? "Warm" :
temperature > 10 ? "Cool" : "Cold"
'''
result = jsonatapy.evaluate(expression, data)
# Returns: "Warm"
```

## Real-world examples

### API Response Transformation

```python
import jsonatapy

api_response = {
    "data": {
        "user": {
            "id": 123,
            "firstName": "Alice",
            "lastName": "Smith",
            "orders": [
                {"id": 1, "total": 100},
                {"id": 2, "total": 200}
            ]
        }
    }
}

expr = jsonatapy.compile('''
{
    "userId": data.user.id,
    "fullName": data.user.firstName & " " & data.user.lastName,
    "totalSpent": $sum(data.user.orders.total)
}
''')

result = expr.evaluate(api_response)
# {"userId": 123, "fullName": "Alice Smith", "totalSpent": 300}
```

### ETL Pipeline

```python
import jsonatapy

raw_data = {
    "records": [
        {"name": "alice", "status": "active", "amount": 100},
        {"name": "bob", "status": "inactive", "amount": 200},
        {"name": "charlie", "status": "active", "amount": 150}
    ]
}

transform = jsonatapy.compile('''
records[status="active"].{
    "name": $uppercase(name),
    "value": $round(amount * 1.1, 2)
}
''')

result = transform.evaluate(raw_data)
assert result == [{"name": "ALICE", "value": 110}, {"name": "CHARLIE", "value": 165}]
```

### E-Commerce Order Processing

```python
import jsonatapy

orders_data = {
    "orders": [
        {
            "id": "ORD-001",
            "customer": "Alice",
            "items": [
                {"product": "Widget", "price": 10.99, "qty": 2},
                {"product": "Gadget", "price": 24.99, "qty": 1}
            ],
            "status": "pending"
        },
        {
            "id": "ORD-002",
            "customer": "Bob",
            "items": [
                {"product": "Doohickey", "price": 5.99, "qty": 5}
            ],
            "status": "shipped"
        }
    ]
}

# Calculate total value of all orders
expression = '''
{
    "totalOrders": $count(orders),
    "totalRevenue": $round($sum(orders.items.(price * qty)), 2),
    "pendingOrders": $count(orders[status='pending']),
    "averageOrderValue": $round($sum(orders.items.(price * qty)) / $count(orders), 2)
}
'''

result = jsonatapy.evaluate(expression, orders_data)
assert result == {
    "totalOrders": 2,
    "totalRevenue": 76.92,
    "pendingOrders": 1,
    "averageOrderValue": 38.46,
}
```

## See Also

- [API Reference](api.md) - Complete API documentation
- [JSONata Language](jsonata-language.md) - Language specification
- [Optimization tips](optimization-tips.md) for repeated queries
