#set document(title: "Crew documents " + data.number)
#let colours = (ok: rgb("#1e7b34"), warn: rgb("#9a6200"), bad: rgb("#b42318"))
#let icon(tone) = box(width: 8pt, height: 8pt, baseline: 1pt, {
  let pen = 1.2pt + colours.at(tone)
  if tone == "ok" {
    curve(stroke: pen, curve.move((0.5pt, 4.5pt)), curve.line((3pt, 7pt)), curve.line((7.5pt, 1pt)))
  } else if tone == "warn" {
    polygon(stroke: 0.8pt + colours.at(tone), (4pt, 0pt), (8pt, 8pt), (0pt, 8pt))
    place(top + left, curve(stroke: pen, curve.move((4pt, 2.5pt)), curve.line((4pt, 5.5pt))))
  } else {
    curve(stroke: pen, curve.move((1pt, 1pt)), curve.line((7pt, 7pt)), curve.move((7pt, 1pt)), curve.line((1pt, 7pt)))
  }
})
#let chip((tone, word)) = box(stroke: 0.6pt + colours.at(tone), inset: (x: 4pt, y: 2pt), radius: 3pt)[#icon(tone) #text(fill: colours.at(tone), word)]
#let chips = (valid: ("ok", "valid"), expiring: ("warn", "expires during job"), not_valid: ("bad", "not valid"))
#let standings = (
  valid: ("ok", "valid"),
  during: ("warn", "expires during job"),
  before: ("bad", "expires before job"),
  expired: ("bad", "expired"),
  missing: ("bad", "missing"),
)
#let year(on) = int(on.split("-").first())
#let day(on) = {
  let (y, m, d) = on.split("-").map(int)
  let shown = datetime(year: y, month: m, day: d).display("[weekday repr:short] [day padding:none] [month repr:short]")
  if y == year(data.starts) { shown } else { shown + " " + str(y) }
}
#let days = if data.starts == data.ends { day(data.starts) } else { day(data.starts) + " to " + day(data.ends) }
#let person-at(i) = "person-" + str(i)
#let document-at(i, j) = "document-" + str(i) + "-" + str(j)
#let page-of(key) = context locate(label(key)).page()
#let said(document) = if document.standing == "missing" {
  document.type + " missing"
} else if document.standing == "expired" {
  document.type + " expired " + day(document.expires)
} else {
  document.type + " expires " + day(document.expires)
}
#let missing = data.people.map(person => person.documents.filter(document => document.standing == "missing").len()).sum(default: 0)

#place(hide(heading(level: 1)[Cover]))
#text(size: 18pt, weight: "bold")[Crew documents] \
Job #data.number · #data.project

#table(
  columns: (auto, 1fr),
  stroke: none,
  [*Client*], data.client,
  [*Site*], data.site,
  [*Days*], days,
  [*Crew*], str(data.people.len()) + if data.people.len() == 1 { " person" } else { " people" },
  [*Made*], data.made + " · " + data.made_by,
)

#text(weight: "bold")[Crew]
#table(
  columns: (auto, auto, auto, 1fr, auto),
  [*Name*], [*Seat*], [*Documents*], [*Note*], [*Page*],
  ..data.people.enumerate().map(((i, person)) => (
    person.name,
    person.seat,
    chip(chips.at(person.chip)),
    person.documents.filter(document => document.standing != "valid").map(said).join("; ", default: ""),
    page-of(person-at(i)),
  )).flatten(),
)

Documents are judged on the job's days. Each person follows on their own divider page, then the current version of each document their seat needs.
#if missing == 1 [1 document is missing and is named on its person's divider.]
#if missing > 1 [#missing documents are missing and are named on their person's divider.]

#for (i, person) in data.people.enumerate() {
  pagebreak(weak: true)
  masthead
  [#metadata(none)#label(person-at(i))]
  heading(level: 1, person.name)
  [#person.seat · Job #data.number · #days]
  table(
    columns: (1fr, auto),
    stroke: none,
    [*Documents for this seat*], chip(chips.at(person.chip)),
  )
  table(
    columns: (auto, auto, 1fr, auto),
    ..person.documents.enumerate().map(((j, document)) => (
      strong(document.type),
      chip(standings.at(document.standing)),
      if document.link != none {
        [Kept as a link: #document.link. Not in this PDF.]
      } else if document.at == none {
        text(fill: colours.bad)[Missing: no document on file. Not in this PDF.]
      } else {
        document.file + if document.expires == none { " · no expiry" } else { " · expires " + day(document.expires) }
      },
      if document.at == none { [] } else [p. #page-of(document-at(i, j))],
    )).flatten(),
  )
  [The pages after this one are the current version of each document above, in this order. A photo or scan is placed as a page; a PDF is added as it is.]
  for (j, document) in person.documents.enumerate() {
    if document.at != none {
      let file = sys.inputs.files.at(document.at)
      let mark = [#place(hide(heading(level: 2, document.type)))#metadata(none)#label(document-at(i, j))]
      if file.pages == none {
        page[#mark#image(file.bytes, width: 100%, height: 100%, fit: "contain")]
      } else {
        for n in range(1, file.pages + 1) {
          page(width: auto, height: auto, margin: 0pt)[#if n == 1 { mark }#image(file.bytes, page: n)]
        }
      }
    }
  }
}
