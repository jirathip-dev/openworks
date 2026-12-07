#set document(title: "Sheet " + data.number)
= Sheet #data.number

#table(
  columns: (1fr, auto),
  [*What*], [*How many*],
  ..data.lines.map(line => (line.what, str(line.count))).flatten(),
)
