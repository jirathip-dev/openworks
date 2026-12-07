#set document(title: "Job order " + data.number + " revision " + data.revision)
= Job order #data.number, revision #data.revision

Client #data.client \
Site #data.site \
Dates #data.starts to #data.ends

== Lines
#table(
  columns: (auto, 1fr),
  [*No.*], [*Line*],
  ..data.lines.enumerate().map(((at, line)) => (str(at + 1), line)).flatten(),
)

#table(
  columns: (auto, 1fr, 1fr),
  [], [*Name*], [*Time*],
  [Issued], data.issued_by, data.issued_at,
  [Received], data.received_by, data.received_at,
)
