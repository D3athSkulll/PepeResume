// Shared look of the README pictures.  typst compile docs/<name>.typ docs/<name>.png --ppi 144
#let green = rgb("#4c8237")
#let blue = rgb("#2a6596")
#let ink = rgb("#1d2a16")
#let soft = rgb("#5b6b50")
#let line-c = rgb("#b9caa9")
#let pale = rgb("#f4f9ee")
#let look(w, h, body) = {
  set page(width: w, height: h, margin: 0pt, fill: white)
  set text(font: "Segoe UI", size: 11pt, fill: ink)
  body
}
#let at(x, y, body) = place(top + left, dx: x, dy: y, body)
#let card(x, y, w, h, body, fill: white, stroke: 1pt + line-c, inset: 10pt) = at(x, y, block(width: w, height: h, fill: fill, stroke: stroke, radius: 8pt, inset: inset, body))
#let bar(x, y, w, h: 4pt, c: line-c) = at(x, y, rect(width: w, height: h, radius: 2pt, fill: c))
#let arrow(x1, y1, x2, y2, c: green) = {
  at(0pt, 0pt, line(start: (x1, y1), end: (x2, y2), stroke: 1.6pt + c))
  let a = calc.atan2((x2 - x1).pt(), (y2 - y1).pt())
  let p(t, r) = (x2 + r * calc.cos(a + t), y2 + r * calc.sin(a + t))
  at(0pt, 0pt, polygon(fill: c, (x2, y2), p(155deg, 8pt), p(205deg, 8pt)))
}
