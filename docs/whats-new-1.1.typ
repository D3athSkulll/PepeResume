#import "style.typ": *
#show: look.with(760pt, 484pt)
#at(28pt, 22pt, text(size: 22pt, weight: "bold")[New in PepeResume 1.1])
#let cell(x, y, title, note) = {
  card(x, y, 340pt, 190pt, [], fill: pale)
  at(x + 16pt, y + 142pt, block(width: 308pt)[#set par(leading: 0.5em); #text(weight: "bold", size: 13.5pt, title) \ #text(size: 10.5pt, fill: soft, note)])
}
#let page-pic(x, y, c, name: true, k: 1) = {
  card(x, y, 78pt * k, 104pt * k, [], inset: 0pt)
  bar(x + 22pt * k, y + 9pt * k, 34pt * k, h: 5pt * k, c: c)
  for (i, w) in (56, 50, 58, 44, 56, 52, 40).enumerate() { bar(x + 10pt * k, y + (24pt + i * 11pt) * k, w * 1pt * k, h: 3pt * k, c: if calc.rem(i, 3) == 0 { c } else { line-c }) }
}
#let pill(x, y, w, t, on: false) = at(x, y, block(width: w, height: 22pt, radius: 6pt, fill: if on { rgb("#b4d49e") } else { white }, stroke: 1pt + line-c, align(center + horizon, text(size: 10pt, t))))

// 1 layout panel
#cell(28pt, 66pt, "Layout panel")[Change colors, sizes and gaps. PDF and LaTeX follow.]
#at(44pt, 84pt, text(size: 10pt)[Accent])
#for (i, c) in (blue, green, rgb("#a8481f"), rgb("#6b2f8a"), ink).enumerate() { at(122pt + i * 20pt, 84pt, circle(radius: 6.5pt, fill: c, stroke: if i == 1 { 2pt + rgb("#b4d49e") } else { none })) }
#for (i, (t, v)) in (("Body text", 0.45), ("Margins", 0.3), ("Line spacing", 0.6)).enumerate() {
  let y = 110pt + i * 26pt
  at(44pt, y, text(size: 10pt, t))
  bar(122pt, y + 5pt, 96pt)
  bar(122pt, y + 5pt, 96pt * v, c: green)
  at(122pt + 96pt * v - 5pt, y + 2pt, circle(radius: 5pt, fill: green))
}
#arrow(230pt, 132pt, 256pt, 132pt)
#page-pic(268pt, 80pt, green)

// 2 shared layout
#cell(392pt, 66pt, "Shared layout")[Set it once per folder. Any resume can keep its own.]
#page-pic(412pt, 80pt, blue)
#arrow(498pt, 118pt, 540pt, 104pt)
#arrow(498pt, 140pt, 540pt, 154pt)
#page-pic(548pt, 78pt, blue, k: 0.5)
#page-pic(548pt, 136pt, blue, k: 0.5)
#page-pic(646pt, 100pt, rgb("#a8481f"), k: 0.5)
#at(626pt, 158pt, block(width: 80pt, align(center, text(size: 9pt, fill: soft)[keeps its own])))

// 3 my details
#cell(28pt, 274pt, "My details")[Change a phone number once, then tick the resumes to update.]
#card(44pt, 290pt, 124pt, 104pt, inset: 10pt)[#text(weight: "bold", size: 10.5pt)[My details]]
#for (i, t) in ("Contacts", "Jobs", "Projects", "Skills").enumerate() { at(56pt, 314pt + i * 18pt, text(size: 10pt, fill: soft, t)) }
#arrow(176pt, 342pt, 212pt, 342pt)
#for (i, (t, on)) in (("Software.typ", true), ("Full_CV.typ", true), ("Design.typ", false)).enumerate() {
  let y = 302pt + i * 28pt
  at(224pt, y, rect(width: 14pt, height: 14pt, radius: 3pt, fill: if on { blue } else { white }, stroke: 1pt + if on { blue } else { line-c }))
  if on { at(0pt, 0pt, curve(stroke: 1.6pt + white, curve.move((227pt, y + 7.5pt)), curve.line((230pt, y + 10.5pt)), curve.line((235.5pt, y + 4pt)))) }
  at(246pt, y + 2.5pt, text(size: 11pt, t))
}

// 4 highlights or summary
#cell(392pt, 274pt, "Highlights, Summary or Both")[Choose what prints under your name.]
#card(412pt, 290pt, 300pt, 104pt, [])
#bar(512pt, 300pt, 100pt, h: 7pt, c: blue)
#pill(430pt, 318pt, 84pt, "Highlights", on: true)
#pill(520pt, 318pt, 84pt, "Summary")
#pill(610pt, 318pt, 84pt, "Both")
#at(430pt, 356pt, text(size: 10pt)[Final year CS  •  Rust and C  •  12 merged PRs])
#bar(430pt, 378pt, 262pt, h: 3pt)
