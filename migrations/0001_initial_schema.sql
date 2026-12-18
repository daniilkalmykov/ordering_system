-- Preserve the full range of the Rust domain's u64 monetary minor units.
-- Unconstrained NUMERIC and the integer check reject fractions without rounding.
CREATE TABLE products (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    price NUMERIC NOT NULL,
    is_active BOOLEAN NOT NULL,
    CONSTRAINT products_price_range
        CHECK (price = trunc(price) AND price BETWEEN 0 AND 18446744073709551615)
);

CREATE TABLE stocks (
    product_id UUID PRIMARY KEY REFERENCES products (id),
    available BIGINT NOT NULL,
    reserved BIGINT NOT NULL,
    CONSTRAINT stocks_available_range
        CHECK (available BETWEEN 0 AND 4294967295),
    CONSTRAINT stocks_reserved_range
        CHECK (reserved BETWEEN 0 AND 4294967295),
    CONSTRAINT stocks_total_range
        CHECK (available + reserved <= 4294967295)
);

CREATE TABLE orders (
    id UUID PRIMARY KEY,
    status TEXT NOT NULL,
    CONSTRAINT orders_status_valid
        CHECK (status IN ('Pending', 'Confirmed', 'Completed', 'Cancelled'))
);

CREATE TABLE order_items (
    order_id UUID NOT NULL REFERENCES orders (id),
    product_id UUID NOT NULL REFERENCES products (id),
    quantity BIGINT NOT NULL,
    unit_price NUMERIC NOT NULL,
    position BIGINT NOT NULL,
    PRIMARY KEY (order_id, product_id),
    CONSTRAINT order_items_unique_position
        UNIQUE (order_id, position),
    CONSTRAINT order_items_quantity_range
        CHECK (quantity BETWEEN 1 AND 4294967295),
    CONSTRAINT order_items_unit_price_range
        CHECK (unit_price = trunc(unit_price) AND unit_price BETWEEN 0 AND 18446744073709551615),
    CONSTRAINT order_items_position_nonnegative
        CHECK (position >= 0),
    CONSTRAINT order_items_total_price_range
        CHECK (quantity * unit_price <= 18446744073709551615)
);

-- Nonempty orders, aggregate total-price overflow and legal status transitions
-- are enforced by the domain/application and the transactional repository.
