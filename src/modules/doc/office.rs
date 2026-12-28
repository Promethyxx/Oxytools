use super::*;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use std::collections::HashMap;

// ════════════════════════════════════════════════════════════════════════
//  DOCX / ODT — structured reading (headings, bold, italic, lists, tables)
// ════════════════════════════════════════════════════════════════════════

#[derive(Default)]
struct Tableau {
    lignes: Vec<Vec<Vec<Inline>>>,
    ligne: Vec<Vec<Inline>>,
    cellule: Vec<Inline>,
}

#[derive(Default)]
struct Constructeur {
    blocs: Vec<Block>,
    courant: Vec<Inline>,
    titre: Option<u8>,
    puce: bool,
    tableau: Tableau,
    profondeur_tableau: u32,
}

impl Constructeur {
    fn texte(&mut self, texte: &str, gras: bool, italique: bool) {
        if texte.is_empty() {
            return;
        }
        match (self.courant.last_mut(), gras, italique) {
            (Some(Inline::Text(t)), false, false)
            | (Some(Inline::Bold(t)), true, false)
            | (Some(Inline::Italic(t)), false, true)
            | (Some(Inline::BoldItalic(t)), true, true) => t.push_str(texte),
            _ => {
                let texte = texte.to_string();
                self.courant.push(match (gras, italique) {
                    (true, true) => Inline::BoldItalic(texte),
                    (true, false) => Inline::Bold(texte),
                    (false, true) => Inline::Italic(texte),
                    (false, false) => Inline::Text(texte),
                });
            }
        }
    }

    fn fin_paragraphe(&mut self) {
        if std::mem::take(&mut self.puce) && !self.courant.is_empty() {
            self.courant.insert(0, Inline::Text("• ".to_string()));
        }
        let contenu = std::mem::take(&mut self.courant);
        let titre = self.titre.take();
        if self.profondeur_tableau > 0 {
            if !contenu.is_empty() {
                if !self.tableau.cellule.is_empty() {
                    self.tableau.cellule.push(Inline::Text(" ".to_string()));
                }
                self.tableau.cellule.extend(contenu);
            }
            return;
        }
        self.blocs.push(match titre {
            Some(niveau) => Block::Heading(niveau, contenu),
            None => Block::Paragraph(contenu),
        });
    }

    // Nested tables are flattened into the cell that holds them
    fn debut_tableau(&mut self) {
        self.profondeur_tableau += 1;
    }

    fn fin_cellule(&mut self) {
        if self.profondeur_tableau == 1 {
            let cellule = std::mem::take(&mut self.tableau.cellule);
            self.tableau.ligne.push(cellule);
        }
    }

    fn fin_ligne(&mut self) {
        if self.profondeur_tableau == 1 {
            let ligne = std::mem::take(&mut self.tableau.ligne);
            self.tableau.lignes.push(ligne);
        }
    }

    fn fin_tableau(&mut self) {
        self.profondeur_tableau = self.profondeur_tableau.saturating_sub(1);
        if self.profondeur_tableau == 0 {
            let lignes = std::mem::take(&mut self.tableau).lignes;
            if !lignes.is_empty() {
                self.blocs.push(Block::Table(lignes));
            }
        }
    }
}

fn attribut(element: &BytesStart, nom: &str) -> Option<String> {
    element
        .try_get_attribute(nom)
        .ok()
        .flatten()
        .map(|a| a.value.to_string())
}

fn entite(reference: &str) -> String {
    let brut = format!("&{reference};");
    match quick_xml::escape::unescape(&brut) {
        Ok(u) => u.into_owned(),
        Err(_) => brut,
    }
}

fn lire_partie(path: &Path, nom: &str) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Open error {:?}: {}", path, e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("ZIP read error {:?}: {}", path, e))?;
    let mut partie = archive
        .by_name(nom)
        .map_err(|e| format!("{} not found in {:?}: {}", nom, path, e))?;
    let mut xml = String::new();
    partie
        .read_to_string(&mut xml)
        .map_err(|e| format!("XML read error: {}", e))?;
    Ok(xml)
}

/// A DOCX toggle such as `<w:b/>` is on unless it says otherwise
fn actif(element: &BytesStart) -> bool {
    !matches!(
        attribut(element, "w:val").as_deref(),
        Some("0" | "false" | "none" | "off")
    )
}

fn niveau_de_style(style: &str) -> Option<u8> {
    let style = style.to_ascii_lowercase();
    if style == "title" || style == "titre" {
        return Some(1);
    }
    let niveau = ["heading", "titre"]
        .iter()
        .find_map(|prefixe| style.strip_prefix(prefixe))?;
    niveau.parse().ok().filter(|n| (1..=6).contains(n))
}

pub(super) fn lire_docx_blocs(path: &Path) -> Result<Vec<Block>, String> {
    let xml = lire_partie(path, "word/document.xml")?;
    let mut reader = Reader::from_str(&xml);
    let mut c = Constructeur::default();
    let (mut dans_ppr, mut dans_texte, mut gras, mut italique) = (false, false, false, false);
    // Text boxes are written twice, the fallback copy is ignored
    let mut repli = 0u32;

    loop {
        let evenement = reader
            .read_event()
            .map_err(|e| format!("XML parsing error: {}", e))?;
        let vide = matches!(evenement, Event::Empty(_));
        match evenement {
            Event::Start(e) | Event::Empty(e) => match e.name().into_inner() {
                "mc:Fallback" if !vide => repli += 1,
                _ if repli > 0 => {}
                "w:p" if vide => c.fin_paragraphe(),
                "w:pPr" if !vide => dans_ppr = true,
                "w:pStyle" => {
                    if let Some(niveau) = attribut(&e, "w:val").and_then(|s| niveau_de_style(&s)) {
                        c.titre = Some(niveau);
                    }
                }
                "w:outlineLvl" => {
                    if let Some(niveau) = attribut(&e, "w:val").and_then(|v| v.parse::<u8>().ok())
                        && niveau < 6
                    {
                        c.titre = Some(niveau + 1);
                    }
                }
                "w:numPr" => c.puce = true,
                "w:r" => (gras, italique) = (false, false),
                "w:b" if !dans_ppr => gras = actif(&e),
                "w:i" if !dans_ppr => italique = actif(&e),
                "w:t" if !vide => dans_texte = true,
                "w:tab" if !dans_ppr => c.texte("\t", gras, italique),
                "w:br" | "w:cr" => {
                    if c.profondeur_tableau > 0 {
                        c.texte(" ", gras, italique);
                    } else {
                        let titre = c.titre;
                        c.fin_paragraphe();
                        c.titre = titre;
                    }
                }
                "w:tbl" if !vide => c.debut_tableau(),
                "w:tc" if vide => c.fin_cellule(),
                _ => {}
            },
            Event::End(e) => match e.name().into_inner() {
                "mc:Fallback" => repli = repli.saturating_sub(1),
                _ if repli > 0 => {}
                "w:p" => c.fin_paragraphe(),
                "w:pPr" => dans_ppr = false,
                "w:t" => dans_texte = false,
                "w:tc" => c.fin_cellule(),
                "w:tr" => c.fin_ligne(),
                "w:tbl" => c.fin_tableau(),
                _ => {}
            },
            Event::Text(t) if dans_texte && repli == 0 => {
                let brut = t.into_inner();
                let texte = quick_xml::escape::unescape(&brut).unwrap_or(brut.clone());
                c.texte(&texte, gras, italique);
            }
            Event::GeneralRef(r) if dans_texte && repli == 0 => {
                c.texte(&entite(&r), gras, italique);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(c.blocs)
}

pub(super) fn lire_odt_blocs(path: &Path) -> Result<Vec<Block>, String> {
    let xml = lire_partie(path, "content.xml")?;
    let mut reader = Reader::from_str(&xml);
    let mut c = Constructeur::default();
    let mut styles: HashMap<String, (bool, bool)> = HashMap::new();
    let mut style_courant = String::new();
    let mut pile: Vec<(bool, bool)> = Vec::new();
    let mut paragraphes = 0u32;
    // Comments and tracked deletions are not part of the text
    let mut ignore = 0u32;

    loop {
        let evenement = reader
            .read_event()
            .map_err(|e| format!("XML parsing error: {}", e))?;
        let vide = matches!(evenement, Event::Empty(_));
        let (gras, italique) = pile.last().copied().unwrap_or_default();
        match evenement {
            Event::Start(e) | Event::Empty(e) => match e.name().into_inner() {
                "office:annotation" | "text:tracked-changes" if !vide => ignore += 1,
                _ if ignore > 0 => {}
                "style:style" => style_courant = attribut(&e, "style:name").unwrap_or_default(),
                "style:text-properties" => {
                    let gras = attribut(&e, "fo:font-weight").as_deref() == Some("bold");
                    let italique = attribut(&e, "fo:font-style").as_deref() == Some("italic");
                    styles.insert(style_courant.clone(), (gras, italique));
                }
                nom @ ("text:p" | "text:h") => {
                    if nom == "text:h" {
                        let niveau = attribut(&e, "text:outline-level")
                            .and_then(|v| v.parse::<u8>().ok())
                            .unwrap_or(1);
                        c.titre = Some(niveau.clamp(1, 6));
                    }
                    if vide {
                        c.fin_paragraphe();
                    } else {
                        paragraphes += 1;
                        let style =
                            attribut(&e, "text:style-name").and_then(|n| styles.get(&n).copied());
                        pile.push(style.unwrap_or_default());
                    }
                }
                "text:span" if !vide => {
                    let (g, i) = attribut(&e, "text:style-name")
                        .and_then(|n| styles.get(&n).copied())
                        .unwrap_or_default();
                    pile.push((gras || g, italique || i));
                }
                "text:list-item" => c.puce = true,
                "text:s" => {
                    let nombre = attribut(&e, "text:c")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1);
                    c.texte(&" ".repeat(nombre.min(1000)), gras, italique);
                }
                "text:tab" => c.texte("\t", gras, italique),
                "text:line-break" => {
                    if c.profondeur_tableau > 0 {
                        c.texte(" ", gras, italique);
                    } else {
                        c.fin_paragraphe();
                    }
                }
                "table:table" if !vide => c.debut_tableau(),
                "table:table-cell" if vide => c.fin_cellule(),
                _ => {}
            },
            Event::End(e) => match e.name().into_inner() {
                "office:annotation" | "text:tracked-changes" => ignore = ignore.saturating_sub(1),
                _ if ignore > 0 => {}
                "text:p" | "text:h" => {
                    paragraphes = paragraphes.saturating_sub(1);
                    pile.pop();
                    c.fin_paragraphe();
                }
                "text:span" => {
                    pile.pop();
                }
                "table:table-cell" => c.fin_cellule(),
                "table:table-row" => c.fin_ligne(),
                "table:table" => c.fin_tableau(),
                _ => {}
            },
            Event::Text(t) if paragraphes > 0 && ignore == 0 => {
                let brut = t.into_inner();
                let texte = quick_xml::escape::unescape(&brut).unwrap_or(brut.clone());
                c.texte(&texte, gras, italique);
            }
            Event::GeneralRef(r) if paragraphes > 0 && ignore == 0 => {
                c.texte(&entite(&r), gras, italique);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(c.blocs)
}

// ════════════════════════════════════════════════════════════════════════
//  WRITERS from blocks — plain text, HTML, Markdown
// ════════════════════════════════════════════════════════════════════════

fn brut(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|i| match i {
            Inline::Text(t) | Inline::Bold(t) | Inline::Italic(t) | Inline::BoldItalic(t) => {
                t.as_str()
            }
        })
        .collect()
}

pub(super) fn blocs_vers_texte(blocs: &[Block]) -> String {
    let lignes: Vec<String> = blocs
        .iter()
        .map(|bloc| match bloc {
            Block::Heading(_, inlines) | Block::Paragraph(inlines) => brut(inlines),
            Block::Table(lignes) => lignes
                .iter()
                .map(|l| l.iter().map(|c| brut(c)).collect::<Vec<_>>().join(" | "))
                .collect::<Vec<_>>()
                .join("\n"),
        })
        .collect();
    lignes.join("\n").trim().to_string()
}

/// The text of a list item without its bullet, `None` for any other block
fn element_de_liste(bloc: &Block) -> Option<Vec<Inline>> {
    let Block::Paragraph(inlines) = bloc else {
        return None;
    };
    let Some(Inline::Text(premier)) = inlines.first() else {
        return None;
    };
    // Once saved and read again, the bullet is merged with the text after it
    let reste = premier.strip_prefix("• ")?;
    let mut element = inlines.clone();
    if reste.is_empty() {
        element.remove(0);
    } else {
        element[0] = Inline::Text(reste.to_string());
    }
    Some(element)
}

/// Headings are bold already, the flag saved with their runs would repeat it
fn sans_gras(inlines: &[Inline]) -> Vec<Inline> {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Bold(t) => Inline::Text(t.clone()),
            Inline::BoldItalic(t) => Inline::Italic(t.clone()),
            autre => autre.clone(),
        })
        .collect()
}

fn inlines_vers_html(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(t) => xml_escape(t),
            Inline::Bold(t) => format!("<strong>{}</strong>", xml_escape(t)),
            Inline::Italic(t) => format!("<em>{}</em>", xml_escape(t)),
            Inline::BoldItalic(t) => format!("<strong><em>{}</em></strong>", xml_escape(t)),
        })
        .collect()
}

pub(super) fn blocs_vers_html(blocs: &[Block]) -> String {
    let mut html = String::new();
    let mut liste = false;
    for bloc in blocs {
        let element = element_de_liste(bloc);
        if element.is_some() != liste {
            liste = element.is_some();
            html.push_str(if liste { "<ul>\n" } else { "</ul>\n" });
        }
        match (element, bloc) {
            (Some(inlines), _) => {
                html.push_str(&format!("<li>{}</li>\n", inlines_vers_html(&inlines)));
            }
            (None, Block::Heading(niveau, inlines)) => html.push_str(&format!(
                "<h{niveau}>{}</h{niveau}>\n",
                inlines_vers_html(&sans_gras(inlines))
            )),
            (None, Block::Paragraph(inlines)) if !inlines.is_empty() => {
                html.push_str(&format!("<p>{}</p>\n", inlines_vers_html(inlines)));
            }
            (None, Block::Paragraph(_)) => {}
            (None, Block::Table(lignes)) => {
                html.push_str("<table border=\"1\">\n");
                for ligne in lignes {
                    html.push_str("<tr>");
                    for cellule in ligne {
                        html.push_str(&format!("<td>{}</td>", inlines_vers_html(cellule)));
                    }
                    html.push_str("</tr>\n");
                }
                html.push_str("</table>\n");
            }
        }
    }
    if liste {
        html.push_str("</ul>\n");
    }
    html
}

fn inlines_vers_md(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| {
            let (texte, marque) = match inline {
                Inline::Text(t) => (t, ""),
                Inline::Bold(t) => (t, "**"),
                Inline::Italic(t) => (t, "*"),
                Inline::BoldItalic(t) => (t, "***"),
            };
            let coeur = texte.trim();
            if marque.is_empty() || coeur.is_empty() {
                return texte.clone();
            }
            // Markers must touch the text, spaces stay outside
            texte.replacen(coeur, &format!("{marque}{coeur}{marque}"), 1)
        })
        .collect()
}

pub(super) fn blocs_vers_md(blocs: &[Block]) -> String {
    let mut md = String::new();
    let mut liste = false;
    for bloc in blocs {
        let element = element_de_liste(bloc);
        let est_element = element.is_some();
        let morceau = match (element, bloc) {
            (Some(inlines), _) => format!("- {}", inlines_vers_md(&inlines)),
            (None, Block::Heading(niveau, inlines)) => {
                format!("{} {}", "#".repeat(usize::from(*niveau)), brut(inlines))
            }
            (None, Block::Paragraph(inlines)) => inlines_vers_md(inlines),
            (None, Block::Table(lignes)) => {
                let colonnes = lignes.iter().map(Vec::len).max().unwrap_or(0);
                let mut rangees: Vec<String> = lignes
                    .iter()
                    .map(|ligne| {
                        let cellules: String = (0..colonnes)
                            .map(|i| {
                                let cellule = ligne.get(i).map_or(String::new(), |c| {
                                    inlines_vers_md(c).replace('|', "\\|")
                                });
                                format!(" {cellule} |")
                            })
                            .collect();
                        format!("|{cellules}")
                    })
                    .collect();
                if !rangees.is_empty() {
                    rangees.insert(1, format!("|{}", "---|".repeat(colonnes)));
                }
                rangees.join("\n")
            }
        };
        if morceau.is_empty() {
            continue;
        }
        if !md.is_empty() {
            md.push_str(if liste && est_element { "\n" } else { "\n\n" });
        }
        liste = est_element;
        md.push_str(&morceau);
    }
    md.push('\n');
    md
}
