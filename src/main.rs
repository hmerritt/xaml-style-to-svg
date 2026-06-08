use roxmltree::Document;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Resolve input and define output paths
    let input_path = resolve_input_path()?;
    let output_dir = "output_svgs";

    println!("Reading XAML data from: {}", input_path.display());

    fs::create_dir_all(output_dir)?;
    let xml_data = fs::read_to_string(input_path)?;
    let doc = Document::parse(&xml_data)?;

    // Traverse the document for all <Style> nodes
    for node in doc.descendants().filter(|n| n.has_tag_name("Style")) {
        // Extract the x:Key attribute to use as the base filename
        let key = node
            .attributes()
            .find(|a| a.name() == "Key")
            .map(|a| a.value().replace(".", "_"))
            .unwrap_or_else(|| "UnknownIcon".to_string());

        let mut outline_path = None;
        let mut filled_path = None;
        let mut layers = Vec::new();

        // Examine child elements to locate Setters
        for child in node.descendants().filter(|n| n.has_tag_name("Setter")) {
            let property = child.attribute("Property");

            match property {
                Some("OutlineIconData") => {
                    outline_path = child.attribute("Value");
                }
                Some("FilledIconData") => {
                    filled_path = child.attribute("Value");
                }
                Some("Layers") => {
                    // Extract all ThemedIconLayer elements within this Setter
                    for layer_node in child
                        .descendants()
                        .filter(|n| n.tag_name().name().ends_with("ThemedIconLayer"))
                    {
                        if let Some(path_data) = layer_node.attribute("PathData") {
                            let layer_type = layer_node.attribute("LayerType").unwrap_or("Base");
                            let opacity = layer_node.attribute("Opacity");
                            layers.push((layer_type, path_data, opacity));
                        }
                    }
                }
                _ => {}
            }
        }

        // Generate the SVG files based on extracted data
        if let Some(path) = outline_path {
            write_svg(output_dir, &format!("{}_Outline.svg", key), path, None)?;
        }

        if let Some(path) = filled_path {
            write_svg(output_dir, &format!("{}_Filled.svg", key), path, None)?;
        }

        if !layers.is_empty() {
            write_layered_svg(output_dir, &format!("{}_Layered.svg", key), &layers)?;
        }

        println!("Processed: {}", key);
    }

    println!(
        "Conversion complete. SVGs are located in the '{}' directory.",
        output_dir
    );
    Ok(())
}

/// Constructs and writes a single-path SVG.
fn write_svg(
    dir: &str,
    filename: &str,
    path_data: &str,
    fill_color: Option<&str>,
) -> std::io::Result<()> {
    let fill = fill_color.unwrap_or("currentColor");
    let svg_content = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16">
  <path d="{}" fill="{}" />
</svg>"#,
        path_data, fill
    );

    let filepath = Path::new(dir).join(filename);
    let mut file = fs::File::create(filepath)?;
    file.write_all(svg_content.as_bytes())?;
    Ok(())
}

/// Constructs and writes a composite layered SVG, mapping logical layer types to hex colors.
fn write_layered_svg(
    dir: &str,
    filename: &str,
    layers: &[(&str, &str, Option<&str>)],
) -> std::io::Result<()> {
    let mut paths_html = String::new();

    for (layer_type, path_data, opacity_opt) in layers {
        let fill = match *layer_type {
            "Accent" => "#0078D7",
            "Base" => "#000000",
            "Alt" | "AccentContrast" => "#FFFFFF",
            _ => "#808080",
        };

        let opacity_attr = match opacity_opt {
            Some(val) => format!(r#" opacity="{}""#, val),
            None => String::new(),
        };

        paths_html.push_str(&format!(
            "\n  <path d=\"{}\" fill=\"{}\"{} />",
            path_data, fill, opacity_attr
        ));
    }

    let svg_content = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16">{}
</svg>"#,
        paths_html
    );

    let filepath = Path::new(dir).join(filename);
    let mut file = fs::File::create(filepath)?;
    file.write_all(svg_content.as_bytes())?;
    Ok(())
}

fn resolve_input_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let default_path = PathBuf::from("icons.xaml");

    if default_path.exists() {
        return Ok(default_path);
    }

    // Traverse the current directory for an alternative
    for entry in fs::read_dir(".")?.flatten() {
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("xaml") {
            return Ok(path);
        }
    }

    Err("No .xaml file could be located in the current directory.".into())
}
