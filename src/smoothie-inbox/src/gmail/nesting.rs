use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::iter::successors;

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, ParseOpts, QualName, local_name, ns, parse_fragment};

const CHUNK: usize = 4096;
const ROOT: usize = 0;

pub(super) fn nests_past(html: &str, deepest: usize) -> bool {
    let sink = Depths {
        most_hops: deepest + 1,
        most_nodes: html.len() + CHUNK,
        nodes: RefCell::new(vec![Node::default()]),
        past: Cell::new(false),
    };
    let context = QualName::new(None, ns!(html), local_name!("div"));
    let mut parser = parse_fragment(sink, ParseOpts::default(), context, Vec::new(), false);
    let mut rest = html;
    while !rest.is_empty() {
        let (chunk, after) = rest.split_at(rest.ceil_char_boundary(CHUNK));
        parser.process(StrTendril::from_slice(chunk));
        if parser.tokenizer.sink.sink.past.get() {
            return true;
        }
        rest = after;
    }
    parser.finish()
}

#[derive(Clone)]
struct Handle {
    at: usize,
    name: Option<QualName>,
    integrates_html: bool,
}

#[derive(Default)]
struct Node {
    parent: Option<usize>,
    kids: Vec<usize>,
}

struct Depths {
    nodes: RefCell<Vec<Node>>,
    past: Cell<bool>,
    most_hops: usize,
    most_nodes: usize,
}

impl Depths {
    fn add(&self, name: Option<QualName>, integrates_html: bool) -> Handle {
        let mut nodes = self.nodes.borrow_mut();
        nodes.push(Node::default());
        if nodes.len() > self.most_nodes {
            self.past.set(true);
        }
        Handle {
            at: nodes.len() - 1,
            name,
            integrates_html,
        }
    }

    fn parent(&self, of: &Handle) -> Option<usize> {
        self.nodes.borrow()[of.at].parent
    }

    fn put(&self, parent: usize, child: NodeOrText<Handle>) {
        let NodeOrText::AppendNode(child) = child else {
            return;
        };
        let mut nodes = self.nodes.borrow_mut();
        nodes[child.at].parent = Some(parent);
        nodes[parent].kids.push(child.at);
        let hops = successors(Some(parent), |&at| nodes[at].parent)
            .take(self.most_hops + 1)
            .count();
        if hops > self.most_hops {
            self.past.set(true);
        }
    }
}

impl TreeSink for Depths {
    type Handle = Handle;
    type Output = bool;
    type ElemName<'a> = &'a QualName;

    fn finish(self) -> bool {
        self.past.get()
    }

    fn parse_error(&self, _: Cow<'static, str>) {}

    fn get_document(&self) -> Handle {
        Handle {
            at: ROOT,
            name: None,
            integrates_html: false,
        }
    }

    fn elem_name<'a>(&'a self, target: &'a Handle) -> &'a QualName {
        target
            .name
            .as_ref()
            .expect("the parser asks only elements for their name")
    }

    fn create_element(&self, name: QualName, _: Vec<Attribute>, flags: ElementFlags) -> Handle {
        self.add(Some(name), flags.mathml_annotation_xml_integration_point)
    }

    fn create_comment(&self, _: StrTendril) -> Handle {
        self.add(None, false)
    }

    fn create_pi(&self, _: StrTendril, _: StrTendril) -> Handle {
        self.add(None, false)
    }

    fn append(&self, parent: &Handle, child: NodeOrText<Handle>) {
        self.put(parent.at, child);
    }

    fn append_before_sibling(&self, sibling: &Handle, child: NodeOrText<Handle>) {
        self.put(self.parent(sibling).unwrap_or(ROOT), child);
    }

    fn append_based_on_parent_node(
        &self,
        element: &Handle,
        prev_element: &Handle,
        child: NodeOrText<Handle>,
    ) {
        self.put(self.parent(element).unwrap_or(prev_element.at), child);
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}

    fn get_template_contents(&self, target: &Handle) -> Handle {
        target.clone()
    }

    fn same_node(&self, x: &Handle, y: &Handle) -> bool {
        x.at == y.at
    }

    fn set_quirks_mode(&self, _: QuirksMode) {}

    fn add_attrs_if_missing(&self, _: &Handle, _: Vec<Attribute>) {}

    fn remove_from_parent(&self, target: &Handle) {
        self.nodes.borrow_mut()[target.at].parent = None;
    }

    fn reparent_children(&self, node: &Handle, new_parent: &Handle) {
        let mut nodes = self.nodes.borrow_mut();
        let mut kids = std::mem::take(&mut nodes[node.at].kids);
        kids.retain(|&kid| nodes[kid].parent == Some(node.at));
        for &kid in &kids {
            nodes[kid].parent = Some(new_parent.at);
        }
        nodes[new_parent.at].kids.append(&mut kids);
    }

    fn is_mathml_annotation_xml_integration_point(&self, target: &Handle) -> bool {
        target.integrates_html
    }
}

#[cfg(test)]
mod tests {
    use super::nests_past;

    #[test]
    fn nesting_is_counted_as_the_parser_builds_it() {
        let nested = |depth| "<div>".repeat(depth);
        assert!(!nests_past(&nested(500), 500));
        assert!(nests_past(&nested(501), 500));
    }

    #[test]
    fn a_long_mail_that_leaves_its_tags_open_is_not_deep() {
        for open in [
            "<p>a",
            "<ul><li>a<li>b</ul>",
            "<p><b><font color=red>a",
            "<a name=x>a",
            "<img src=x><br>",
            "<div>a</div>",
        ] {
            assert!(!nests_past(&open.repeat(5000), 500), "{open}");
        }
        let rows = "<tr><td><b><span>a<td>b".repeat(5000);
        assert!(!nests_past(&format!("<table>{rows}</table>"), 500));
    }

    #[test]
    fn open_styles_a_parser_repeats_in_every_paragraph_count() {
        let styles = "<b><i><u><s><em><strong><code><big><small><tt>".repeat(3);
        let html = format!("<p>{styles}</p>{}", "<p>a</p>".repeat(5000));
        assert!(nests_past(&html, 500));
    }
}
