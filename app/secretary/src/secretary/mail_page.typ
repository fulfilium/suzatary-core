// One message on letter paper. Its strings are a stranger's: each is placed as text, and nothing
// here evaluates one. `MailPage` in mail_page.rs is its data.
#import "/schema/MailPage.typ" as page-of
#import "/schema/Header.typ" as header

#let mail = json("/state.json")
#let lines = page-of.lines(mail)
#let attachments = page-of.attachments(mail)

// A line is set from the side its first letter is written from.
#let side(words) = {
  let first = words.match(regex("\p{L}"))
  let leftward = regex("[\p{Hebrew}\p{Arabic}\p{Syriac}\p{Thaana}\p{Nko}]")
  if first != none and first.text.contains(leftward) { rtl } else { ltr }
}
#let line(words) = {
  set text(dir: side(words))
  // A paragraph of spaces alone has no height.
  if words.trim() == "" { par("\u{200b}") } else { par(words.replace("\t", "    ")) }
}

#let sheet = {
  grid(
    columns: (auto, 1fr), column-gutter: 1em, row-gutter: 0.6em,
    ..page-of
      .headers(mail)
      .map(h => (text(weight: "bold", header.name(h)), align(left, line(header.value(h)))))
      .flatten()
  )
  std.line(length: 100%, stroke: 0.5pt)
  for words in lines { line(words) }
  if attachments.len() > 0 {
    std.line(length: 100%, stroke: 0.5pt)
    line("Attachments, not included: " + attachments.join(", "))
  }
}

#let paper = (width: 8.5in, height: 11in)
#let margin = 1in
#set page(..paper, margin: margin, footer: context {
  let (last,) = counter(page).final()
  if last > 1 { align(center, text(size: 10pt, counter(page).display("1 of 1", both: true))) }
})
#set text(font: "Libertinus Serif", lang: "en", hyphenate: false, ligatures: false)
#set par(spacing: 0.65em, leading: 0.65em, justify: false)

// The largest size whose sheet fits one page, else 11pt over as many as it needs.
#context {
  let room = (width: paper.width - 2 * margin, height: paper.height - 2 * margin)
  let fits(size) = {
    measure(width: room.width, { set text(size: size); sheet }).height <= room.height
  }
  // More than one page holds at 10pt, so measuring it would only take time.
  let long = lines.len() > 60 or lines.map(str.len).sum(default: 0) > 40000
  let size = if not long { (12pt, 11pt, 10pt).find(fits) }
  set text(size: if size == none { 11pt } else { size })
  sheet
}
