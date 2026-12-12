-- Report headlines for the dashboard (#262). `polsim telemetry report --json`
-- (#256) runs on Paul's machine and its output is uploaded to the dashboard
-- Worker, which keeps one row per report. Aggregates only: no install IDs.
CREATE TABLE reports (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  created_day  TEXT NOT NULL,
  json         TEXT NOT NULL
);
