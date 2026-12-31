// Short items on one line with a dot between them. A line never starts or ends with a dot.
#let tagline(items) = layout(size => {
  let dot = [ #h(1.5pt)•#h(1.5pt) ]
  let lines = ((),)
  for item in items {
    let longer = lines.last() + (item,)
    if longer.len() > 1 and measure(longer.join(dot)).width > size.width { lines.push((item,)) } else { lines.last() = longer }
  }
  lines.map(line => line.join(dot)).join(linebreak())
})

