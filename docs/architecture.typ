#import "style.typ": *
#show: look.with(700pt, 330pt)
#let box-t(x, y, w, h, title, note, c: green, fill: white) = card(x, y, w, h, fill: fill, stroke: 1.4pt + c)[
  #set align(center + horizon)
  #set par(leading: 0.45em)
  #text(weight: "bold", size: 12.5pt, title) \ #text(size: 9.5pt, fill: soft, note)
]
#let head(x, w, t) = at(x, 16pt, block(width: w, align(center, text(size: 9.5pt, weight: "bold", fill: green, tracking: 1pt, upper(t)))))
#head(24pt, 160pt, "You edit")
#head(262pt, 176pt, "One shared library")
#head(516pt, 160pt, "You get")

#box-t(24pt, 48pt, 160pt, 62pt, "Window", [forms, code, drag and drop])
#box-t(24pt, 130pt, 160pt, 62pt, "Terminal", [the same edits by keyboard])

#box-t(262pt, 48pt, 176pt, 144pt, "Document", [reads the Typst file and \ changes only the part \ you edited], c: blue, fill: rgb("#eef4fa"))

#box-t(516pt, 48pt, 160pt, 62pt, "Typst compiler", [live page and PDF])
#box-t(516pt, 130pt, 160pt, 62pt, "LaTeX export", [`.tex` for Overleaf])

#arrow(184pt, 79pt, 260pt, 100pt)
#arrow(184pt, 161pt, 260pt, 140pt)
#arrow(438pt, 100pt, 514pt, 79pt)
#arrow(438pt, 140pt, 514pt, 161pt)

#box-t(170pt, 244pt, 168pt, 62pt, "resume.typ", [your resume, plain Typst], c: ink, fill: pale)
#box-t(362pt, 244pt, 168pt, 62pt, "pepe-resume.json", [shared layout, my details], c: ink, fill: pale)
#arrow(290pt, 194pt, 270pt, 242pt, c: blue)
#arrow(280pt, 242pt, 300pt, 194pt, c: blue)
#arrow(410pt, 194pt, 430pt, 242pt, c: blue)
#arrow(420pt, 242pt, 400pt, 194pt, c: blue)
