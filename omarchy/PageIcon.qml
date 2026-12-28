import QtQuick
import QtQuick.Shapes

// The same drawing as assets/glyph-on.svg and glyph-off.svg, in the theme's color.
Item {
  id: root
  property bool on: false
  property color color: "white"
  property real size: 16
  implicitWidth: size
  implicitHeight: size

  Shape {
    width: 24
    height: 24
    scale: root.size / 24
    transformOrigin: Item.TopLeft
    preferredRendererType: Shape.CurveRenderer
    ShapePath {
      fillColor: root.color
      strokeWidth: -1
      fillRule: ShapePath.OddEvenFill
      PathSvg {
        path: root.on
          ? "M6 3H18A3 3 0 0 1 21 6V12.4H15.4A3 3 0 0 0 12.4 15.4V21H6A3 3 0 0 1 3 18V6A3 3 0 0 1 6 3ZM7 7.1V8.9H17V7.1ZM7 11.1V12.9H11.5V11.1ZM14.2 20.4V15.7A1.5 1.5 0 0 1 15.7 14.2H20.4Z"
          : "M6 3H18A3 3 0 0 1 21 6V13.6L13.6 21H6A3 3 0 0 1 3 18V6A3 3 0 0 1 6 3ZM6 4.7A1.3 1.3 0 0 0 4.7 6V18A1.3 1.3 0 0 0 6 19.3H12.2V15.2A3 3 0 0 1 15.2 12.2H19.3V6A1.3 1.3 0 0 0 18 4.7ZM13.9 18.3L18.3 13.9H15.2A1.3 1.3 0 0 0 13.9 15.2ZM7 7.1V8.8H17V7.1ZM7 11.1V12.8H11V11.1Z"
      }
    }
  }
}
