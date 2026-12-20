import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Dialogs as Dialogs
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import net.lemche.pumpface

Kirigami.ApplicationWindow {
    id: window

    // For the tests.
    readonly property alias view: view
    readonly property alias mouse: mouse
    readonly property alias labelField: labelField
    readonly property alias secondsBox: secondsBox
    readonly property alias themeBox: themeBox
    readonly property alias widgetColour: widgetColour
    readonly property alias closeDialog: closeDialog
    readonly property alias backgroundDialog: backgroundDialog

    readonly property bool selected: view.selectedKind.length > 0
    property bool closing: false

    function kindName(kind: string): string {
        switch (kind) {
        case "arc":
            return qsTr("Dial");
        case "ring":
            return qsTr("Ring");
        case "bar":
            return qsTr("Bar");
        case "value":
            return qsTr("Number");
        case "graph":
            return qsTr("Graph");
        case "clock":
            return qsTr("Clock");
        case "date":
            return qsTr("Date");
        case "text":
            return qsTr("Text");
        }
        return "";
    }

    function add(kind: string): void {
        if (view.add(kind)) {
            mouse.forceActiveFocus();
        } else {
            showPassiveNotification(qsTr("The layout is full: there is no room for more widgets."));
        }
        view.redraw();
    }

    title: view.changed ? qsTr("%1 (not saved)").arg(view.layoutName) : view.layoutName
    width: Kirigami.Units.gridUnit * 46
    height: Kirigami.Units.gridUnit * 48
    minimumWidth: Kirigami.Units.gridUnit * 30
    minimumHeight: Kirigami.Units.gridUnit * 24

    onClosing: close => {
        if (view.changed && !window.closing) {
            close.accepted = false;
            closeDialog.open();
        }
    }

    component ColourSetting: ColumnLayout {
        id: setting

        required property string label
        required property color colour
        // Not the theme's.
        required property bool own

        signal chosen(chosen: color)
        signal reset

        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing

        Controls.Label {
            text: setting.label
        }
        RowLayout {
            spacing: Kirigami.Units.smallSpacing

            Rectangle {
                Layout.preferredWidth: Kirigami.Units.gridUnit * 2
                Layout.preferredHeight: choose.implicitHeight
                radius: Kirigami.Units.cornerRadius
                color: setting.colour
                border.color: Kirigami.ColorUtils.linearInterpolation(Kirigami.Theme.backgroundColor, Kirigami.Theme.textColor, Kirigami.Theme.frameContrast)
            }
            Controls.Button {
                id: choose

                Layout.fillWidth: true
                text: qsTr("Choose…")
                icon.name: "color-picker"
                Accessible.name: qsTr("Choose: %1").arg(setting.label)
                onClicked: {
                    colourDialog.setting = setting;
                    colourDialog.selectedColor = setting.colour;
                    colourDialog.open();
                }
            }
            Controls.Button {
                icon.name: "edit-reset"
                enabled: setting.own
                Accessible.name: qsTr("Use the theme's colour")
                Controls.ToolTip.text: qsTr("Use the theme's colour")
                Controls.ToolTip.visible: hovered
                Controls.ToolTip.delay: Kirigami.Units.toolTipDelay
                onClicked: setting.reset()
            }
        }
    }

    component AddAction: Kirigami.Action {
        required property string kind

        text: window.kindName(kind)
        onTriggered: window.add(kind)
    }

    pageStack.initialPage: Kirigami.Page {
        title: view.layoutName.length > 0 ? view.layoutName : qsTr("No layout")

        actions: [
            Kirigami.Action {
                text: qsTr("Add")
                icon.name: "list-add"
                enabled: view.layoutName.length > 0

                AddAction {
                    kind: "arc"
                }
                AddAction {
                    kind: "ring"
                }
                AddAction {
                    kind: "bar"
                }
                AddAction {
                    kind: "value"
                }
                AddAction {
                    kind: "graph"
                }
                AddAction {
                    kind: "clock"
                }
                AddAction {
                    kind: "date"
                }
                AddAction {
                    kind: "text"
                }
            },
            Kirigami.Action {
                text: qsTr("Background")
                icon.name: "preferences-desktop-wallpaper"
                enabled: view.layoutName.length > 0
                onTriggered: backgroundDialog.open()
            },
            Kirigami.Action {
                text: qsTr("Undo")
                icon.name: "edit-undo"
                shortcut: StandardKey.Undo
                enabled: view.canUndo
                onTriggered: {
                    view.undo();
                    view.redraw();
                }
            },
            Kirigami.Action {
                text: qsTr("Redo")
                icon.name: "edit-redo"
                shortcut: StandardKey.Redo
                enabled: view.canRedo
                onTriggered: {
                    view.redo();
                    view.redraw();
                }
            },
            Kirigami.Action {
                text: qsTr("Save to panel")
                icon.name: "document-save"
                shortcut: StandardKey.Save
                enabled: view.changed
                displayHint: Kirigami.DisplayHint.KeepVisible
                onTriggered: {
                    if (view.save()) {
                        window.showPassiveNotification(qsTr("Saved"));
                    }
                }
            }
        ]

        header: ColumnLayout {
            spacing: 0

            Kirigami.InlineMessage {
                Layout.fillWidth: true
                position: Kirigami.InlineMessage.Position.Header
                type: Kirigami.MessageType.Error
                visible: view.error.length > 0
                text: qsTr("Something is wrong with the layout: %1").arg(view.error)
            }

            Kirigami.InlineMessage {
                Layout.fillWidth: true
                position: Kirigami.InlineMessage.Position.Header
                type: Kirigami.MessageType.Warning
                visible: view.conflict
                text: qsTr("Another program changed this layout. Saving replaces that version, and keeps a copy with ~ after its name.")
                actions: Kirigami.Action {
                    text: qsTr("Drop my changes")
                    icon.name: "edit-undo-history"
                    onTriggered: view.discard()
                }
            }
        }

        footer: Controls.ToolBar {
            Controls.Label {
                anchors.fill: parent
                elide: Text.ElideMiddle
                verticalAlignment: Text.AlignVCenter
                text: qsTr("%1 · %2 × %3 pixels").arg(view.file).arg(view.panelWidth).arg(view.panelHeight)
            }
        }

        RowLayout {
            anchors.fill: parent
            spacing: Kirigami.Units.largeSpacing

            Item {
                id: space

                // The largest size that fits and keeps the panel's shape.
                readonly property real fit: Math.max(0.01, Math.min(width / view.panelWidth, height / view.panelHeight))

                Layout.fillWidth: true
                Layout.fillHeight: true

                PanelView {
                    id: view

                    anchors.centerIn: parent
                    width: Math.round(panelWidth * space.fit)
                    height: Math.round(panelHeight * space.fit)
                }

                // Shows where the panel ends when its background is as dark as the window.
                Rectangle {
                    anchors.fill: view
                    anchors.margins: -border.width
                    color: "transparent"
                    border.color: Kirigami.ColorUtils.linearInterpolation(Kirigami.Theme.backgroundColor, Kirigami.Theme.textColor, Kirigami.Theme.frameContrast)
                }

                Rectangle {
                    id: frame

                    visible: window.selected
                    x: view.x + view.selectedX * space.fit
                    y: view.y + view.selectedY * space.fit
                    width: view.selectedWidth * space.fit
                    height: view.selectedHeight * space.fit
                    color: "transparent"
                    border.color: Kirigami.Theme.highlightColor
                    border.width: 2

                    Repeater {
                        // The corners and the middle of each side, as parts of the width and height.
                        model: [[0, 0], [0.5, 0], [1, 0], [0, 0.5], [1, 0.5], [0, 1], [0.5, 1], [1, 1]]

                        Rectangle {
                            required property var modelData

                            width: Kirigami.Units.smallSpacing * 2
                            height: width
                            radius: width / 2
                            x: modelData[0] * frame.width - width / 2
                            y: modelData[1] * frame.height - height / 2
                            color: Kirigami.Theme.highlightColor
                            border.color: Kirigami.Theme.backgroundColor
                        }
                    }
                }

                MouseArea {
                    id: mouse

                    readonly property real reach: Kirigami.Units.smallSpacing * 2 / space.fit

                    // To the panel's pixels.
                    function panelX(x: real): real {
                        return (x - view.x) / space.fit;
                    }
                    function panelY(y: real): real {
                        return (y - view.y) / space.fit;
                    }

                    anchors.fill: parent
                    activeFocusOnTab: true
                    hoverEnabled: true
                    cursorShape: Qt.ArrowCursor

                    onPressed: event => {
                        forceActiveFocus();
                        view.press(panelX(event.x), panelY(event.y), reach);
                        cursorShape = view.cursorAt(panelX(event.x), panelY(event.y), reach);
                    }
                    onPositionChanged: event => {
                        if (pressed) {
                            view.drag(panelX(event.x), panelY(event.y), event.modifiers & Qt.ShiftModifier);
                            drawSoon.start();
                        } else {
                            cursorShape = view.cursorAt(panelX(event.x), panelY(event.y), reach);
                        }
                    }
                    onReleased: {
                        view.release();
                        drawSoon.start();
                    }
                    onCanceled: view.release()

                    Keys.onPressed: event => {
                        const step = event.modifiers & Qt.ShiftModifier ? 10 : 1;
                        switch (event.key) {
                        case Qt.Key_Left:
                            view.nudge(-step, 0);
                            break;
                        case Qt.Key_Right:
                            view.nudge(step, 0);
                            break;
                        case Qt.Key_Up:
                            view.nudge(0, -step);
                            break;
                        case Qt.Key_Down:
                            view.nudge(0, step);
                            break;
                        case Qt.Key_Delete:
                        case Qt.Key_Backspace:
                            view.remove();
                            break;
                        case Qt.Key_Escape:
                            view.selectNone();
                            break;
                        default:
                            return;
                        }
                        event.accepted = true;
                        drawSoon.start();
                    }
                }
            }

            Kirigami.Separator {
                Layout.fillHeight: true
            }

            ColumnLayout {
                Layout.fillWidth: false
                Layout.preferredWidth: Kirigami.Units.gridUnit * 13
                Layout.alignment: Qt.AlignTop
                spacing: Kirigami.Units.largeSpacing

                Kirigami.Heading {
                    level: 2
                    text: window.selected ? window.kindName(view.selectedKind) : qsTr("Layout")
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    visible: !window.selected
                    enabled: view.layoutName.length > 0
                    spacing: Kirigami.Units.smallSpacing

                    Controls.Label {
                        text: qsTr("Theme")
                    }
                    Controls.ComboBox {
                        id: themeBox

                        Layout.fillWidth: true
                        Accessible.name: qsTr("Theme")
                        textRole: "text"
                        valueRole: "value"
                        model: [
                            {
                                value: "quantum-dark",
                                text: qsTr("Quantum Dark")
                            },
                            {
                                value: "quantum-light",
                                text: qsTr("Quantum Light")
                            },
                            {
                                value: "pumpface",
                                text: qsTr("Pumpface")
                            },
                            {
                                value: "minimal",
                                text: qsTr("Minimal")
                            },
                            {
                                value: "high-contrast",
                                text: qsTr("High contrast")
                            }
                        ]
                        currentIndex: model.findIndex(choice => choice.value === view.theme)
                        onActivated: {
                            view.changeTheme(currentValue);
                            currentIndex = Qt.binding(() => model.findIndex(choice => choice.value === view.theme));
                            view.redraw();
                        }
                    }
                }

                ColourSetting {
                    visible: !window.selected
                    enabled: view.layoutName.length > 0
                    label: qsTr("Background colour")
                    colour: view.backgroundColour
                    own: view.ownBackgroundColour
                    onChosen: chosen => {
                        view.changeBackgroundColour(chosen);
                        view.redraw();
                    }
                    onReset: {
                        view.resetBackgroundColour();
                        view.redraw();
                    }
                }

                Controls.Label {
                    Layout.fillWidth: true
                    visible: !window.selected
                    wrapMode: Text.WordWrap
                    text: qsTr("Click a widget to select it. Drag it to move it, or drag its frame to resize it.\n\nHold Shift while dragging to leave the grid.\n\nUse Add to place a new widget.")
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    visible: ["arc", "ring", "bar", "value", "graph"].includes(view.selectedKind)
                    spacing: Kirigami.Units.smallSpacing

                    Controls.Label {
                        text: qsTr("Shows")
                    }
                    Controls.ComboBox {
                        Layout.fillWidth: true
                        Accessible.name: qsTr("Shows")
                        model: view.sensorTitles()
                        currentIndex: view.selectedSensor
                        onActivated: index => {
                            view.changeSensor(index);
                            currentIndex = Qt.binding(() => view.selectedSensor);
                            view.redraw();
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    visible: window.selected && !["clock", "date"].includes(view.selectedKind)
                    spacing: Kirigami.Units.smallSpacing

                    Controls.Label {
                        text: view.selectedKind === "text" ? qsTr("Text") : qsTr("Label")
                    }
                    Controls.TextField {
                        id: labelField

                        Layout.fillWidth: true
                        Accessible.name: view.selectedKind === "text" ? qsTr("Text") : qsTr("Label")
                        maximumLength: 200
                        text: view.selectedLabel
                        onTextEdited: {
                            view.changeLabel(text);
                            drawSoon.start();
                        }
                    }
                }

                ColumnLayout {
                    visible: view.selectedKind === "text"
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing

                    Controls.ComboBox {
                        Layout.fillWidth: true
                        Accessible.name: qsTr("Alignment")
                        model: [qsTr("Left"), qsTr("Centre"), qsTr("Right")]
                        currentIndex: view.textAlign
                        onActivated: index => {
                            view.changeTextStyle(index, view.textBold);
                            currentIndex = Qt.binding(() => view.textAlign);
                            view.redraw();
                        }
                    }
                    Controls.CheckBox {
                        text: qsTr("Bold")
                        checked: view.textBold
                        onToggled: {
                            view.changeTextStyle(view.textAlign, checked);
                            checked = Qt.binding(() => view.textBold);
                            view.redraw();
                        }
                    }
                }

                ColumnLayout {
                    visible: view.selectedKind === "clock"
                    spacing: Kirigami.Units.smallSpacing

                    Controls.CheckBox {
                        id: secondsBox

                        text: qsTr("Show seconds")
                        checked: view.clockSeconds
                        onToggled: {
                            view.changeClock(checked, view.clockTwelveHour);
                            checked = Qt.binding(() => view.clockSeconds);
                            view.redraw();
                        }
                    }
                    Controls.CheckBox {
                        text: qsTr("12-hour clock")
                        checked: view.clockTwelveHour
                        onToggled: {
                            view.changeClock(view.clockSeconds, checked);
                            checked = Qt.binding(() => view.clockTwelveHour);
                            view.redraw();
                        }
                    }
                }

                ColumnLayout {
                    visible: view.selectedKind === "date"
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing

                    Controls.Label {
                        text: qsTr("Written as")
                    }
                    Controls.ComboBox {
                        Layout.fillWidth: true
                        Accessible.name: qsTr("Written as")
                        model: [qsTr("Saturday 19 December"), qsTr("2026-12-19")]
                        currentIndex: view.dateIso ? 1 : 0
                        onActivated: index => {
                            view.changeDate(index === 1);
                            currentIndex = Qt.binding(() => view.dateIso ? 1 : 0);
                            view.redraw();
                        }
                    }
                }

                ColourSetting {
                    id: widgetColour

                    visible: window.selected
                    label: qsTr("Colour")
                    colour: view.selectedColour
                    own: view.ownColour
                    onChosen: chosen => {
                        view.changeColour(chosen);
                        view.redraw();
                    }
                    onReset: {
                        view.resetColour();
                        view.redraw();
                    }
                }

                Controls.Label {
                    visible: window.selected
                    color: Kirigami.Theme.disabledTextColor
                    text: qsTr("%1 × %2 pixels\nat %3, %4").arg(Math.round(view.selectedWidth)).arg(Math.round(view.selectedHeight)).arg(Math.round(view.selectedX)).arg(Math.round(view.selectedY))
                }

                Controls.Button {
                    visible: window.selected
                    text: qsTr("Delete")
                    icon.name: "edit-delete"
                    onClicked: {
                        view.remove();
                        view.redraw();
                    }
                }
            }
        }
    }

    Kirigami.PromptDialog {
        id: closeDialog

        title: qsTr("Save the changes?")
        subtitle: qsTr("The panel keeps showing the saved layout until you save.")
        standardButtons: Kirigami.Dialog.Save | Kirigami.Dialog.Discard | Kirigami.Dialog.Cancel
        onAccepted: {
            if (view.save()) {
                window.close();
            }
        }
        onDiscarded: {
            window.closing = true;
            window.close();
        }
    }

    Dialogs.ColorDialog {
        id: colourDialog

        // Which setting it was opened for.
        property ColourSetting setting

        title: qsTr("Choose a colour")
        onAccepted: setting.chosen(selectedColor)
    }

    BackgroundDialog {
        id: backgroundDialog

        view: view
        onChanged: drawSoon.start()
    }

    // Drawing takes longer than a mouse movement, so several movements share one picture.
    Timer {
        id: drawSoon

        interval: 1
        onTriggered: view.redraw()
    }

    // Draws when the second changes, as the daemon does.
    Timer {
        interval: 1 // With 0 a repeating timer never starts.
        repeat: true
        running: true
        onTriggered: interval = view.refresh()
    }

    // For --picture. The load needs two readings, and OpenLinkHub a moment to answer.
    Timer {
        interval: 2500
        running: view.picture.length > 0
        onTriggered: {
            const saved = window.pageStack.grabToImage(result => Qt.exit(result.saveToFile(view.picture) ? 0 : 1));
            if (!saved) {
                Qt.exit(1);
            }
        }
    }
}
