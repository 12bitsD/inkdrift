import unittest

from inkdrift_worker.svg import SvgError, sanitize_svg


def wrap(body: str) -> str:
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">{body}</svg>'


class SanitizeSvgTest(unittest.TestCase):
    def test_keeps_static_shapes(self):
        rect = '<rect x="1" y="2" width="10" height="10" fill="red"/>'
        result = sanitize_svg(wrap(rect))
        self.assertIn("<rect", result)

    def test_keeps_safe_smil_animation(self):
        animate_r = '<animate attributeName="r" from="1" to="8" dur="2s" repeatCount="indefinite"/>'
        animate_transform = (
            '<animateTransform attributeName="transform" type="rotate" from="0" to="90" dur="1s"/>'
        )
        result = sanitize_svg(
            wrap(
                f'<circle cx="5" cy="5" r="4">{animate_r}</circle>'
                f'<rect width="10" height="10">{animate_transform}</rect>'
            )
        )
        self.assertIn("<animate ", result)
        self.assertIn("<animateTransform", result)

    def test_keeps_animate_motion_without_attribute_name(self):
        body = '<rect width="4" height="4"><animateMotion path="M0 0 L10 10" dur="1s"/></rect>'
        result = sanitize_svg(wrap(body))
        self.assertIn("<animateMotion", result)

    def test_removes_animation_of_href(self):
        result = sanitize_svg(
            wrap(
                '<a href="https://evil.example"><rect width="1" height="1"/></a>'
                '<circle r="1">'
                '<animate attributeName="href" to="https://evil.example" dur="1s"/>'
                "</circle>"
            )
        )
        self.assertNotIn("<a ", result)
        self.assertNotIn("attributeName", result)
        self.assertNotIn("<animate", result)

    def test_removes_animation_of_style_and_event_handlers(self):
        result = sanitize_svg(
            wrap(
                '<rect width="1" height="1">'
                '<set attributeName="style" to="background:url(https://evil.example)"/>'
                '<animate attributeName="onclick" to="alert(1)" dur="1s"/>'
                '<animate attributeName="onload" to="alert(1)" dur="1s"/>'
                "</rect>"
            )
        )
        self.assertNotIn("<set", result)
        self.assertNotIn("onclick", result)
        self.assertNotIn("onload", result)

    def test_removes_animation_without_attribute_name(self):
        body = '<rect width="1" height="1"><animate from="0" to="1" dur="1s"/></rect>'
        result = sanitize_svg(wrap(body))
        self.assertNotIn("<animate", result)

    def test_animation_value_attributes_drop_dangerous_tokens(self):
        attacks = [
            'values="red;url(https://evil.example/x)"',
            'from="javascript:alert(1)"',
            'to="vbscript:msgbox(1)"',
            'by="expression(alert(1))"',
            'values="@import url(https://evil.example)"',
        ]
        for attack in attacks:
            with self.subTest(attack=attack):
                result = sanitize_svg(
                    wrap(
                        '<rect width="1" height="1">'
                        f'<animate attributeName="opacity" {attack} dur="1s"/>'
                        "</rect>"
                    )
                )
                self.assertNotIn("evil.example", result)
                self.assertNotIn("javascript:", result)
                self.assertNotIn("vbscript:", result)
                self.assertNotIn("expression(", result)
                self.assertNotIn("@import", result)

    def test_animation_value_attributes_keep_plain_values(self):
        animate = (
            '<animate attributeName="fill" dur="1s" values="red;blue" from="red" to="blue" by="5"/>'
        )
        rect = f'<rect width="1" height="1">{animate}</rect>'
        result = sanitize_svg(wrap(rect))
        self.assertIn('values="red;blue"', result)
        self.assertIn('from="red"', result)

    def test_animation_values_cannot_smuggle_external_url(self):
        result = sanitize_svg(
            wrap(
                '<rect width="1" height="1">'
                '<animate attributeName="fill" dur="1s"'
                ' values="red;url(https://evil.example/x)"/>'
                "</rect>"
            )
        )
        self.assertNotIn("evil.example", result)

    def test_static_attacks_still_blocked(self):
        attacks = [
            "<script>alert(1)</script>",
            '<foreignObject><body xmlns="http://www.w3.org/1999/xhtml">hi</body></foreignObject>',
            '<image href="https://evil.example/x.png"/>',
            '<rect width="1" height="1" onclick="alert(1)"/>',
            '<rect width="1" height="1" style="background:url(javascript:alert(1))"/>',
            '<use href="https://evil.example/x.svg#f"/>',
            '<iframe src="https://evil.example"/>',
        ]
        for attack in attacks:
            with self.subTest(attack=attack):
                result = sanitize_svg(wrap(attack))
                self.assertNotIn("evil.example", result)
                self.assertNotIn("script", result)
                self.assertNotIn("onclick", result)
                self.assertNotIn("javascript:", result)
                self.assertNotIn("foreignObject", result)
                self.assertNotIn("iframe", result)

    def test_doctype_rejected(self):
        with self.assertRaises(SvgError):
            sanitize_svg('<!DOCTYPE svg [<!ENTITY x "y">]>' + wrap(""))

    def test_non_svg_rejected(self):
        with self.assertRaises(SvgError):
            sanitize_svg("no svg here")

    def test_css_keyframes_not_usable_via_style_attribute(self):
        # CSS animation/keyframes stay closed: style attribute content with
        # @import or url() is stripped; keyframes have no element home.
        style = "animation: spin 1s; @import url(https://evil.example)"
        rect = f'<rect width="1" height="1" style="{style}"/>'
        result = sanitize_svg(wrap(rect))
        self.assertNotIn("@import", result)
        self.assertNotIn("evil.example", result)


if __name__ == "__main__":
    unittest.main()
