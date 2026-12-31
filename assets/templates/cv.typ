// ============================================================
//  CONTENT — edit only this section for content changes
// ============================================================

#let resume_data = (
  name: "Your Name",

  contact: (
    (
      (label: "+00 0000000000", href: "tel:+000000000000"),
      (label: "you@example.com", href: "mailto:you@example.com"),
      (label: "github.com/you", href: "https://github.com/you"),
    ),
  ),

  // Short items, printed on one line. *bold* works everywhere.
  highlights: ("Your role or degree", "One *strong* fact", "Main skill"),

  summary: "Two lines about *who you are*, your *years of experience* and what you are strongest at.",

  education: (
    (institution: "Your University", from: (8, 2023), to: (5, 2027), degree: "Your degree", score: "Your score"),
  ),

  experience: (
    (
      title: "Role @ Company",
      href: "https://example.com/",
      subtitle: "What the team or product does",
      from: (1, 2026),
      location: "Remote",
      links: (),
      tech: ("Tool one", "Tool two"),
      bullets: (
        "Built *something useful* with a *technique*, achieving a result you can measure.",
      ),
    ),
  ),

  open_source: (
    (
      title: "Project you contribute to",
      href: "https://example.com/",
      from: (1, 2026),
      links: (("https://github.com/you/repo", "Commits"),),
      tech: ("Tool one", "Tool two"),
      bullets: ("Fixed *an issue* in *a part of the project*, improving how it works.",),
    ),
  ),

  // Order of the project headings. Each project goes under its own type.
  project_order: ("Backend",),

  projects: (
    (
      type: "Backend",
      title: "Your project",
      subtitle: "One line saying what it is.",
      links: (("https://github.com/you/project", "GitHub"),),
      tech: ("Tool one", "Tool two"),
      bullets: ("Implemented *the core feature* using *a tool*, achieving what it was for.",),
    ),
  ),

  achievements: ("*Something you won or finished*, and why it matters.",),

  positions: ((text: "*Your position*, at *Organisation*."),),

  skills: (
    (category: "Languages", items: ("One", "Two")),
    (category: "Tools", items: ("One", "Two")),
  ),
)

// ============================================================
//  RENDERING LOGIC — do not edit for content changes
// ============================================================

// Still needed: pos_item uses an icon for its links.
#import "@preview/fontawesome:0.6.0": *

#set page(margin: (x: 1cm, y: 0.3cm))
#set text(size: 9.6pt)

#let accent = color.hsl(240deg, 100%, 25%)
#let grey = rgb("#444")
#let big = 10.5pt

#let date(month, year) = datetime(day: 1, month: month, year: year)
#let format(from, to: none) = {
  from.display("[month repr:short] [year]")
  if to == none {
    " – Present"
  } else if to != from {
    " – "
    to.display("[month repr:short] [year]")
  }
}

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

#let section(content, title: "Title", size: big, color: grey) = {
  v(-5pt)
  text(size: size, fill: color, tracking: 1pt, smallcaps(title))
  linebreak()
  box(height: 1pt, width: 1fr, move(dy: -2pt, line(length: 100%)))
  v(-6pt)
  pad(content, left: 8pt, right: 8pt)
}

#let skillsection(title, skills) = (
  text(title, size: 10pt),
  text(skills.join(", "), weight: "bold", size: 10pt, fill: accent),
)

// Title, linked only when an href is given
#let titletext(title, href) = {
  let t = text(title, size: big, fill: accent, weight: "bold")
  if href != none { link(href, t) } else { t }
}

// "| Commit | Merges" style underlined text links
#let linklabels(links) = {
  if links != none {
    for (url, label) in links {
      text("|")
      h(3pt)
      link(url, underline(offset: 2pt,text(fill: accent,weight:"bold", label)))
      h(3pt)
    }
  }
}

#let techtext(tech) = {
  if tech != none {
    text("|")
    h(4pt)
    let tech-text = if type(tech) == array { tech.join(", ") } else { tech }
    text(tech-text, style: "italic", weight: "regular")
  }
}

#let exp_subsection(title, subtitle, from, to: none, href: none, location: none, links: none, tech: none) = {
  v(0pt)
  titletext(title, href)
  h(3pt)
  linklabels(links)
  techtext(tech)
  h(1fr)
  text(format(from, to: to))
  linebreak()
  text(subtitle, weight: "bold")
}

#let open_src_subsection(title, from, to: none, href: none, location: none, links: none, tech: none) = {
  v(0pt)
  titletext(title, href)
  h(3pt)
  linklabels(links)
  techtext(tech)
  h(1fr)
  text(format(from, to: to))
  linebreak()
}

// `kind` is the project type ("Rust", "Backend & Cloud", ...).
// It is accepted for grouping/metadata; the section heading already shows it.
#let proj_subsection(title, subtitle, kind: none, links: none, tech: none) = {
  v(0pt)
  titletext(title, none)
  h(3pt)
  linklabels(links)
  techtext(tech)
  h(1fr)
  linebreak()
  text(subtitle, weight: "bold")
}

#let aboutsection(rows) = {
  rows.map(row => row.join("  |  ")).join(linebreak())
}

#let titlesection(title, about) = {
  block(width: 100%)[
    #set align(center)
    #v(1pt)
    #text(title, weight: "bold", fill: accent, size: 20pt, tracking: 2pt) \
    #about
  ]
}

#let pos_item(item) = {
  eval(item.text, mode: "markup")
  if item.at("href", default: none) != none {
    h(3pt)
    link(item.href, underline(offset: 2pt,text(fill: accent, weight: "bold", item.at("label", default: "Link"))))
  }
}

// ============================================================
//  RENDER — picks content from the data object below and
//  passes it to the rendering functions above.
//  Only edit this if you are changing layout/structure.
// ============================================================

#let render(data) = {

  // — Header —
  titlesection(data.name, aboutsection(
    data.contact.map(row => row.map(c =>
      link(c.href, text(fill: accent, c.label))
    ))
  ))

  // — Highlights —
  section(title: "Highlights")[
    #tagline(data.highlights.map(item => eval(item, mode: "markup")))
  ]

  // — Summary —
  section(title: "Summary")[
    #eval(data.summary, mode: "markup")
  ]

  // — Education —
  let edu = if type(data.education) == dictionary { (data.education,) } else { data.education }

  section(title: "Education")[
    #for (i, e) in edu.enumerate() {
      text(weight: "bold")[#e.institution]
      h(1fr)
      format(date(..e.from), to: date(..e.to))
      linebreak()
      e.degree
      h(1fr)
      text(style: "italic", weight: "bold", e.at("score", default: e.at("gpa", default: "")))
      if i < edu.len() - 1 { v(-3pt) }
    }
  ]

  // — Experience —
  section(title: "Work Experience")[
    #for entry in data.experience {
      exp_subsection(
        entry.title,
        entry.subtitle,
        date(..entry.from),
        to: if "to" in entry { date(..entry.to) } else { none },
        href: entry.at("href", default: none),
        location: entry.at("location", default: none),
        links: entry.at("links", default: none),
        tech: entry.at("tech", default: none),
      )
      for bullet in entry.bullets [
        - #eval(bullet, mode: "markup")
      ]
      v(-4pt)
    }
    #v(3pt)
  ]

  // — Open Source —
  section(title: "Open Source Contributions")[
    #for entry in data.open_source {
      open_src_subsection(
        entry.title,
        date(..entry.from),
        to: if "to" in entry { date(..entry.to) } else { none },
        href: entry.at("href", default: none),
        location: entry.at("location", default: none),
        links: entry.at("links", default: none),
        tech: entry.at("tech", default: none),
      )
      for bullet in entry.bullets [
        - #eval(bullet, mode: "markup")
      ]
      v(-4pt)
    }
    #v(3pt)
  ]

  // — Projects (one section per project type) —
  let present = data.projects.map(p => p.at("type", default: "Other")).dedup()
  let order = data.at("project_order", default: ())
  let kinds = order.filter(k => k in present) + present.filter(k => k not in order)

  for kind in kinds {
    let group = data.projects.filter(p => p.at("type", default: "Other") == kind)

    section(title: kind + " Projects")[
      #for proj in group {
        proj_subsection(
          proj.title,
          proj.subtitle,
          kind: proj.at("type", default: none),
          links: proj.at("links", default: none),
          tech: proj.at("tech", default: none),
        )
        for bullet in proj.bullets [
          - #eval(bullet, mode: "markup")
        ]
        v(-4pt)
      }
      #v(3pt)
    ]
  }

  // — Achievements —
  section(title: "Achievements")[
    #for item in data.achievements [
      - #eval(item, mode: "markup")
    ]
  ]

  // — Positions of Responsibility —
  section(title: "Positions of Responsibility")[
    #for item in data.positions [
      - #pos_item(item)
    ]
  ]

  // — Technical Skills —
  section(title: "Technical Skills")[
    #v(-4pt)
    #table(
      row-gutter: (-2.5pt),
      columns: (auto, auto),
      align: (horizon, left),
      stroke: (x: none, y: none),
      ..data.skills.map(s => skillsection(s.category, s.items)).flatten()
    )
  ]
}

// ============================================================
//  ENTRY POINT — wire data into the renderer
// ============================================================

#render(resume_data)