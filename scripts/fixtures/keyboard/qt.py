"""A plain Qt text widget with an externally observable result."""

from PySide6.QtWidgets import QApplication, QPlainTextEdit

app = QApplication([])
field = QPlainTextEdit()
field.setWindowTitle("Keyboard probe []")
field.resize(760, 440)
field.textChanged.connect(
    lambda: field.setWindowTitle(f"Keyboard probe [{field.toPlainText()}]")
)
field.show()
app.exec()
