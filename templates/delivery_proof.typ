#set document(title: "Proof of delivery " + data.reference)
= Proof of delivery #data.reference

From #data.source \
Site #data.site, job #data.job \
Planned for #data.day, driver #data.driver

== Lines
#table(
  columns: (1fr, auto, auto),
  [*What*], [*How many*], [*Unit*],
  ..data.lines.map(line => (line.what, line.quantity, line.unit)).flatten(),
)

Delivered to #data.receiver at #data.time \
Signature: #data.signature

== Photos
#for photo in data.photos [- #photo.name, #photo.size bytes]
