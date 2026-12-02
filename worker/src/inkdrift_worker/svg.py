import re
import xml.etree.ElementTree as ET

SVG_NS = "http://www.w3.org/2000/svg"
XLINK_NS = "http://www.w3.org/1999/xlink"
MAX_SVG_BYTES = 4 * 1024 * 1024

ALLOWED_ELEMENTS = {
    "svg",
    "g",
    "defs",
    "symbol",
    "use",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "text",
    "tspan",
    "textPath",
    "title",
    "desc",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "pattern",
    "marker",
    "filter",
    "animate",
    "animateTransform",
    "animateMotion",
    "set",
    "feBlend",
    "feColorMatrix",
    "feComponentTransfer",
    "feComposite",
    "feConvolveMatrix",
    "feDiffuseLighting",
    "feDisplacementMap",
    "feDistantLight",
    "feDropShadow",
    "feFlood",
    "feFuncA",
    "feFuncB",
    "feFuncG",
    "feFuncR",
    "feGaussianBlur",
    "feMerge",
    "feMergeNode",
    "feMorphology",
    "feOffset",
    "fePointLight",
    "feSpecularLighting",
    "feSpotLight",
    "feTile",
    "feTurbulence",
}

ALLOWED_ATTRIBUTES = {
    "id",
    "class",
    "transform",
    "viewBox",
    "preserveAspectRatio",
    "width",
    "height",
    "x",
    "y",
    "x1",
    "x2",
    "y1",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "d",
    "points",
    "pathLength",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "opacity",
    "color",
    "display",
    "visibility",
    "overflow",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "font-stretch",
    "font-variant",
    "letter-spacing",
    "word-spacing",
    "text-anchor",
    "text-decoration",
    "dominant-baseline",
    "alignment-baseline",
    "baseline-shift",
    "direction",
    "unicode-bidi",
    "writing-mode",
    "startOffset",
    "method",
    "spacing",
    "lengthAdjust",
    "textLength",
    "dx",
    "dy",
    "rotate",
    "offset",
    "stop-color",
    "stop-opacity",
    "gradientUnits",
    "gradientTransform",
    "spreadMethod",
    "fx",
    "fy",
    "fr",
    "clip-path",
    "clip-rule",
    "clipPathUnits",
    "mask",
    "maskUnits",
    "maskContentUnits",
    "mask-type",
    "patternUnits",
    "patternContentUnits",
    "patternTransform",
    "markerWidth",
    "markerHeight",
    "markerUnits",
    "refX",
    "refY",
    "orient",
    "marker-start",
    "marker-mid",
    "marker-end",
    "filter",
    "filterUnits",
    "primitiveUnits",
    "in",
    "in2",
    "result",
    "mode",
    "type",
    "values",
    "operator",
    "k1",
    "k2",
    "k3",
    "k4",
    "order",
    "kernelMatrix",
    "divisor",
    "bias",
    "targetX",
    "targetY",
    "edgeMode",
    "kernelUnitLength",
    "surfaceScale",
    "diffuseConstant",
    "specularConstant",
    "specularExponent",
    "scale",
    "xChannelSelector",
    "yChannelSelector",
    "stdDeviation",
    "flood-color",
    "flood-opacity",
    "lighting-color",
    "radius",
    "baseFrequency",
    "numOctaves",
    "seed",
    "stitchTiles",
    "azimuth",
    "elevation",
    "pointsAtX",
    "pointsAtY",
    "pointsAtZ",
    "limitingConeAngle",
    "z",
    "tableValues",
    "slope",
    "intercept",
    "amplitude",
    "exponent",
    "attributeName",
    "attributeType",
    "begin",
    "dur",
    "end",
    "repeatCount",
    "repeatDur",
    "restart",
    "calcMode",
    "keyTimes",
    "keySplines",
    "keyPoints",
    "from",
    "to",
    "by",
    "additive",
    "accumulate",
    "path",
    "style",
}

ANIMATION_ELEMENTS = frozenset(
    {
        "animate",
        "animateTransform",
        "animateMotion",
        "set",
    }
)

# Attributes an animation must never drive: anything that loads external
# resources, injects style, or wires up events.
BLOCKED_ANIMATION_TARGETS = frozenset({"href", "style", "class", "src", "type"})

_ATTRIBUTE_NAME_PATTERN = re.compile(r"[a-zA-Z][\w:.-]*")

ACTIVE_ELEMENTS = {
    "script",
    "foreignObject",
    "iframe",
    "object",
    "embed",
    "image",
    "video",
    "audio",
    "a",
    "discard",
    "feImage",
    "handler",
}


class SvgError(ValueError):
    pass


def _local_name(name: str) -> str:
    return name.rsplit("}", 1)[-1]


def _safe_css_value(value: str) -> bool:
    lowered = value.lower()
    if any(
        token in lowered
        for token in ("javascript:", "expression", "@import", "behavior", "http:", "https:", "//")
    ):
        return False
    if "url(" in lowered:
        return (
            re.fullmatch(r"url\(\s*['\"]?#[a-zA-Z_][\w:.-]*['\"]?\s*\)", value.strip()) is not None
        )
    return True


_ANIMATION_VALUE_ATTRIBUTES = frozenset({"values", "from", "to", "by"})

_DANGEROUS_ANIMATION_VALUE = re.compile(
    r"url\s*\(|javascript:|vbscript:|expression\s*\(|@import|behavior",
    re.IGNORECASE,
)


def _sanitize_attributes(element: ET.Element) -> None:
    for name, value in list(element.attrib.items()):
        if not _attribute_is_safe(name, value):
            del element.attrib[name]


def _attribute_is_safe(name: str, value: str) -> bool:
    local_name = _local_name(name)
    if local_name == "href":
        # Only same-document fragment references survive.
        return bool(re.fullmatch(r"#[a-zA-Z_][\w:.-]*", value))
    if local_name not in ALLOWED_ATTRIBUTES or local_name.startswith("on"):
        return False
    if local_name in _ANIMATION_VALUE_ATTRIBUTES:
        return _DANGEROUS_ANIMATION_VALUE.search(value) is None
    if local_name == "style":
        return _safe_css_value(value)
    return not ("url(" in value.lower() and not _safe_css_value(value))


def _safe_animation(element: ET.Element) -> bool:
    name = element.get("attributeName")
    if name is None:
        # animateMotion drives motion without naming an attribute.
        return _local_name(element.tag) == "animateMotion"
    if not _ATTRIBUTE_NAME_PATTERN.fullmatch(name):
        return False
    local = name.rsplit(":", 1)[-1]
    return not local.startswith("on") and local not in BLOCKED_ANIMATION_TARGETS


def _parse_document(raw_text: str) -> ET.Element:
    if re.search(r"<!DOCTYPE|<!ENTITY", raw_text, flags=re.IGNORECASE):
        raise SvgError("SVG document types and entities are not allowed")
    match = re.search(r"<svg\b[\s\S]*</svg\s*>", raw_text, flags=re.IGNORECASE)
    if match is None:
        raise SvgError("No complete SVG document found")
    candidate = match.group(0)
    if re.search(r"<!DOCTYPE|<!ENTITY", candidate, flags=re.IGNORECASE):
        raise SvgError("SVG document types and entities are not allowed")
    try:
        root = ET.fromstring(candidate)
    except ET.ParseError as error:
        raise SvgError("SVG is not well-formed XML") from error
    if _local_name(root.tag) != "svg":
        raise SvgError("Response root is not an SVG element")
    return root


def _strip_disallowed_children(root: ET.Element) -> None:
    for parent in list(root.iter()):
        for child in list(parent):
            name = _local_name(child.tag)
            if name in ACTIVE_ELEMENTS or name not in ALLOWED_ELEMENTS:
                parent.remove(child)


def _strip_unsafe_animations(root: ET.Element) -> None:
    for parent in list(root.iter()):
        for child in list(parent):
            name = _local_name(child.tag)
            if name in ANIMATION_ELEMENTS and not _safe_animation(child):
                parent.remove(child)


def _serialize(root: ET.Element) -> str:
    ET.register_namespace("", SVG_NS)
    ET.register_namespace("xlink", XLINK_NS)
    result = ET.tostring(root, encoding="utf-8", xml_declaration=True)
    if len(result) > MAX_SVG_BYTES:
        raise SvgError("Sanitized SVG is too large")
    return result.decode("utf-8")


def sanitize_svg(raw_text: str) -> str:
    if len(raw_text.encode("utf-8")) > MAX_SVG_BYTES:
        raise SvgError("SVG response is too large")
    root = _parse_document(raw_text)
    _strip_disallowed_children(root)
    _strip_unsafe_animations(root)
    for element in root.iter():
        _sanitize_attributes(element)
    return _serialize(root)
