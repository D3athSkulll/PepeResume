// — Link style: "labels" (underlined text) or "icons" (Font Awesome) —
#let link_style = "${style}"
#let link_icons = (
  ("github.com", "github"), ("gitlab", "gitlab"), ("linkedin.com", "linkedin"), ("leetcode.com", "code"),
  ("drive.google.com", "google-drive"), ("behance.net", "behance"), ("youtu", "youtube"),
  ("mailto:", "envelope"), ("tel:", "phone"),
)
#let link_names = (
  github: "GitHub", gitlab: "GitLab", "google-drive": "Drive", globe: "Website", linkedin: "LinkedIn",
  behance: "Behance", youtube: "YouTube", code: "Code", link: "Link",
)
#let link_icon(url, label) = {
  let hit = link_icons.find(p => p.at(0) in url)
  if label in link_names { label } else if hit != none { hit.at(1) } else { "globe" }
}
// Both styles take the same height, so switching never moves the lines below.
#let link_glyph(..args) = box(text(fill: accent${edges}, fa-icon(..args)))
#let link_strut = ${strut}
#let link_mark(url, label) = if link_style == "icons" {
  link_glyph(link_icon(url, label))
  h(${gap})
} else {
  link_strut
  underline(offset: 2pt, text(fill: accent, weight: "bold", link_names.at(label, default: label)))
}
#let contact_item(c) = {
  let label = ${contact}
  let href = c.at("href", default: none)
  if link_style == "icons" {
    link_glyph(c.at("icon", default: link_icon(if href == none { "" } else { href }, "")), solid: c.at("solid", default: false))
    h(4pt)
  } else { link_strut }
  if href != none { link(href, label) } else { label }
}
// — end link style —
