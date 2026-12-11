-- SoloDept HQ schema. Idempotent: run on every boot.

CREATE TABLE IF NOT EXISTS departments (
  id            BIGSERIAL PRIMARY KEY,
  slug          TEXT UNIQUE NOT NULL,
  name          TEXT NOT NULL,
  mission       TEXT NOT NULL,
  tasks         TEXT NOT NULL,
  data_sources  TEXT NOT NULL,
  tools         TEXT NOT NULL,
  guardrails    TEXT NOT NULL,
  schedule      TEXT NOT NULL,
  metric        TEXT NOT NULL,
  level         INT  NOT NULL DEFAULT 0,
  streak        INT  NOT NULL DEFAULT 0,
  daily_cap_pence BIGINT NOT NULL DEFAULT 500,
  from_video    BOOLEAN NOT NULL DEFAULT FALSE,
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS runs (
  id            BIGSERIAL PRIMARY KEY,
  department_id BIGINT NOT NULL REFERENCES departments(id) ON DELETE CASCADE,
  summary       TEXT NOT NULL,
  output        TEXT NOT NULL DEFAULT '',
  kind          TEXT NOT NULL DEFAULT 'internal',
  model_tier    TEXT NOT NULL DEFAULT 'cheap',
  tokens        BIGINT NOT NULL DEFAULT 0,
  cost_pence    BIGINT NOT NULL DEFAULT 0,
  status        TEXT NOT NULL DEFAULT 'done',      -- done | pending_approval | approved | rejected
  verdict       TEXT,                              -- passable | not_passable
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS runs_dept_time ON runs(department_id, created_at DESC);

-- Memory: facts (loaded every run), logbook (what happened), lessons (rules from feedback)
CREATE TABLE IF NOT EXISTS memory (
  id            BIGSERIAL PRIMARY KEY,
  department_id BIGINT NOT NULL REFERENCES departments(id) ON DELETE CASCADE,
  kind          TEXT NOT NULL CHECK (kind IN ('fact','logbook','lesson')),
  body          TEXT NOT NULL,
  source_run_id BIGINT REFERENCES runs(id) ON DELETE SET NULL,
  tsv           tsvector GENERATED ALWAYS AS (to_tsvector('english', body)) STORED,
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS memory_tsv ON memory USING GIN (tsv);
CREATE INDEX IF NOT EXISTS memory_dept ON memory(department_id, kind);

CREATE TABLE IF NOT EXISTS customers (
  stripe_customer_id TEXT PRIMARY KEY,
  email         TEXT,
  offer_code    TEXT NOT NULL,
  mode          TEXT NOT NULL,
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- RevenueEvent: one row per Stripe charge or refund, idempotent on the Stripe object id.
CREATE TABLE IF NOT EXISTS revenue_events (
  id            BIGSERIAL PRIMARY KEY,
  stripe_id     TEXT UNIQUE NOT NULL,
  kind          TEXT NOT NULL CHECK (kind IN ('charge','refund')),
  offer_code    TEXT,
  email         TEXT,
  customer_id   TEXT,
  amount_pence  BIGINT NOT NULL,           -- gross for charges, refunded amount for refunds
  fee_pence     BIGINT,                    -- Stripe fee (NULL until reconciled)
  balance_txn   TEXT,
  currency      TEXT NOT NULL DEFAULT 'gbp',
  occurred_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS rev_time ON revenue_events(occurred_at);

CREATE TABLE IF NOT EXISTS expenses (
  id            BIGSERIAL PRIMARY KEY,
  label         TEXT NOT NULL,
  amount_pence  BIGINT NOT NULL,
  spent_on      DATE NOT NULL DEFAULT CURRENT_DATE
);

CREATE TABLE IF NOT EXISTS waitlist (
  id            BIGSERIAL PRIMARY KEY,
  email         TEXT UNIQUE NOT NULL,
  interest      TEXT NOT NULL DEFAULT '',
  source        TEXT NOT NULL DEFAULT 'site',
  created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS stripe_events (
  id            TEXT PRIMARY KEY,
  type          TEXT NOT NULL,
  received_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
