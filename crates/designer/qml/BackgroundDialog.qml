pragma ComponentBehavior: Bound

import QtCore
import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Dialogs as Dialogs
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import net.lemche.pumpface

// Chooses the picture behind the widgets, and which part of it. The canvas follows at once; closing
// the dialogue without OK puts everything back.
Kirigami.Dialog {
    id: dialog

    required property PanelView view

    // For the tests.
    readonly property alias pictureArea: pictureArea

    readonly property bool hasPicture: view.backgroundPicture.length > 0
    readonly property bool cutting: hasPicture && view.backgroundFit === "fill"
    property string problem: ""

    // The canvas must be drawn again.
    signal changed

    function choose(file: url): void {
        problem = view.tryPicture(file);
    }

    function cut(zoom: real, x: real, y: real): void {
        view.tryCut(zoom, x, y);
        changed();
    }

    function zoomTo(zoom: real): void {
        cut(zoom, view.cutX + view.cutWidth / 2, view.cutY + view.cutHeight / 2);
    }

    title: qsTr("Background picture")
    standardButtons: Kirigami.Dialog.Ok | Kirigami.Dialog.Cancel
    padding: Kirigami.Units.largeSpacing
    onOpened: problem = ""
    onAccepted: view.keepBackground()
    onRejected: view.dropBackground()

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Kirigami.InlineMessage {
            Layout.fillWidth: true
            type: Kirigami.MessageType.Error
            visible: dialog.problem.length > 0
            text: qsTr("This picture cannot be used: %1").arg(dialog.problem)
        }

        RowLayout {
            spacing: Kirigami.Units.largeSpacing

            Rectangle {
                id: space

                Layout.preferredWidth: Kirigami.Units.gridUnit * 22
                Layout.preferredHeight: Kirigami.Units.gridUnit * 18
                color: Kirigami.Theme.alternateBackgroundColor
                clip: true

                Kirigami.PlaceholderMessage {
                    anchors.centerIn: parent
                    width: parent.width - Kirigami.Units.gridUnit * 2
                    visible: !dialog.hasPicture
                    icon.name: "viewimage"
                    text: qsTr("No picture")
                    explanation: qsTr("Choose one, or drop one here.")
                }

                Image {
                    id: shown

                    // From picture pixels to the dialogue's.
                    readonly property real fit: Math.min(space.width / Math.max(1, dialog.view.backgroundWidth), space.height / Math.max(1, dialog.view.backgroundHeight))

                    anchors.centerIn: parent
                    width: dialog.view.backgroundWidth * fit
                    height: dialog.view.backgroundHeight * fit
                    visible: dialog.hasPicture
                    source: dialog.view.backgroundPicture
                    clip: true

                    // The part that fills the panel. Its wide border darkens everything else.
                    Rectangle {
                        readonly property real shade: space.width + space.height

                        visible: dialog.cutting
                        x: dialog.view.cutX * shown.fit - shade
                        y: dialog.view.cutY * shown.fit - shade
                        width: dialog.view.cutWidth * shown.fit + 2 * shade
                        height: dialog.view.cutHeight * shown.fit + 2 * shade
                        color: "transparent"
                        border.width: shade
                        border.color: "#a0000000"

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: parent.shade
                            color: "transparent"
                            border.width: 2
                            border.color: Kirigami.Theme.highlightColor
                        }
                    }
                }

                MouseArea {
                    id: pictureArea

                    property point from
                    property point middle

                    anchors.fill: shown
                    enabled: dialog.cutting
                    cursorShape: enabled ? Qt.SizeAllCursor : Qt.ArrowCursor
                    onPressed: event => {
                        const view = dialog.view;
                        from = Qt.point(event.x, event.y);
                        middle = Qt.point(view.cutX + view.cutWidth / 2, view.cutY + view.cutHeight / 2);
                    }
                    onPositionChanged: event => {
                        if (pressed) {
                            dialog.cut(dialog.view.backgroundZoom, middle.x + (event.x - from.x) / shown.fit, middle.y + (event.y - from.y) / shown.fit);
                        }
                    }
                    onWheel: event => dialog.zoomTo(dialog.view.backgroundZoom * Math.pow(1.1, event.angleDelta.y / 120))
                }

                DropArea {
                    anchors.fill: parent
                    onDropped: drop => {
                        if (drop.hasUrls) {
                            dialog.choose(drop.urls[0]);
                            drop.accept(Qt.CopyAction);
                        }
                    }
                }
            }

            // The canvas again, because the dialogue covers it.
            ShaderEffectSource {
                Layout.preferredHeight: Kirigami.Units.gridUnit * 18
                Layout.preferredWidth: Layout.preferredHeight * dialog.view.panelWidth / dialog.view.panelHeight
                sourceItem: dialog.visible ? dialog.view : null
                mipmap: true
            }
        }

        RowLayout {
            spacing: Kirigami.Units.smallSpacing

            Controls.Button {
                text: qsTr("Choose picture…")
                icon.name: "document-open"
                onClicked: fileDialog.open()
            }
            Controls.Button {
                text: qsTr("Remove picture")
                icon.name: "edit-delete"
                enabled: dialog.hasPicture
                onClicked: dialog.view.tryNoPicture()
            }
        }

        Kirigami.FormLayout {
            Layout.fillWidth: true
            enabled: dialog.hasPicture

            Controls.ComboBox {
                Kirigami.FormData.label: qsTr("Show:")
                textRole: "text"
                valueRole: "value"
                model: [
                    {
                        value: "fill",
                        text: qsTr("A part that fills the panel")
                    },
                    {
                        value: "fit",
                        text: qsTr("The whole picture")
                    },
                    {
                        value: "stretch",
                        text: qsTr("The whole picture, stretched")
                    }
                ]
                currentIndex: Math.max(0, model.findIndex(choice => choice.value === dialog.view.backgroundFit))
                onActivated: {
                    dialog.view.tryFit(currentValue);
                    currentIndex = Qt.binding(() => Math.max(0, model.findIndex(choice => choice.value === dialog.view.backgroundFit)));
                    dialog.changed();
                }
            }

            // In steps that look equally large, so the slider goes by the logarithm.
            Controls.Slider {
                Kirigami.FormData.label: qsTr("Zoom:")
                Layout.fillWidth: true
                enabled: dialog.cutting && dialog.view.backgroundMaxZoom > 1
                from: 0
                to: Math.max(0.01, Math.log(dialog.view.backgroundMaxZoom))
                value: Math.log(dialog.view.backgroundZoom)
                onMoved: {
                    dialog.zoomTo(Math.exp(value));
                    value = Qt.binding(() => Math.log(dialog.view.backgroundZoom));
                }
            }

            Controls.Slider {
                Kirigami.FormData.label: qsTr("Darken:")
                Layout.fillWidth: true
                from: 0
                to: 1
                value: dialog.view.backgroundDim
                onMoved: {
                    dialog.view.tryDim(value);
                    value = Qt.binding(() => dialog.view.backgroundDim);
                    dialog.changed();
                }
            }
        }

        Controls.Label {
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            wrapMode: Text.WordWrap
            color: Kirigami.Theme.disabledTextColor
            text: qsTr("Drag the frame to place it, and turn the mouse wheel over the picture to zoom. The panel changes when you save.")
        }
    }

    Dialogs.FileDialog {
        id: fileDialog

        title: qsTr("Choose a picture")
        currentFolder: StandardPaths.writableLocation(StandardPaths.PicturesLocation)
        nameFilters: [qsTr("Pictures (*.jpg *.jpeg *.png *.webp)")]
        onAccepted: dialog.choose(selectedFile)
    }
}
