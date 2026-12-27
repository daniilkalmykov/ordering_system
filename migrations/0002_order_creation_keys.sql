-- Scope: POST /orders. One key identifies one ordered list of items.
CREATE TABLE order_creation_keys (
    request_key TEXT COLLATE "C" PRIMARY KEY,
    product_ids UUID[] NOT NULL,
    quantities BIGINT[] NOT NULL,
    order_id UUID NOT NULL,

    CONSTRAINT order_creation_keys_valid_key
        CHECK (octet_length(request_key) BETWEEN 1 AND 255
               AND btrim(request_key) <> ''),

    -- product_ids[i] and quantities[i] describe the same item.
    CONSTRAINT order_creation_keys_matching_lengths
        CHECK (cardinality(product_ids) = cardinality(quantities)),

    -- The application claims the key before inserting the order.
    -- Both writes must use the same transaction.
    CONSTRAINT order_creation_keys_order_fk
        FOREIGN KEY (order_id) REFERENCES orders (id)
        DEFERRABLE INITIALLY DEFERRED
);
