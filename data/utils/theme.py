lesson_list_font_size = 12
question_font_size = 13
hint_font_size = 13
bit_button_style_off = '''
PushButton, ToolButton, ToggleButton, ToggleToolButton {
    color: black;
	background-color: rgb(170, 170, 0);
    border: 1px solid rgba(0, 0, 0, 0.073);
    border-bottom: 1px solid rgba(0, 0, 0, 0.183);
    border-radius: 5px;
    /* font: 14px 'Segoe UI', 'Microsoft YaHei'; */
    padding: 0;
    outline: none;
}

PushButton:hover, ToolButton:hover, ToggleButton:hover, ToggleToolButton:hover {
    background-color: rgb(180, 180, 0);
}

PushButton:pressed, ToolButton:pressed, ToggleButton:pressed, ToggleToolButton:pressed {
    color: rgba(0, 0, 0, 0.63);
    background-color: rgb(200, 200, 0);
    border-bottom: 1px solid rgba(0, 0, 0, 0.073);
}
'''

bit_button_style_on = '''
PushButton, ToolButton, ToggleButton, ToggleToolButton {
    color: black;
	background-color: rgb(220, 170, 0);
    border: 1px solid rgba(0, 0, 0, 0.073);
    border-bottom: 1px solid rgba(0, 0, 0, 0.183);
    border-radius: 5px;
    /* font: 14px 'Segoe UI', 'Microsoft YaHei'; */
    padding: 0;
    outline: none;
}

PushButton:hover, ToolButton:hover, ToggleButton:hover, ToggleToolButton:hover {
    background-color: rgb(240, 170, 0);
}

PushButton:pressed, ToolButton:pressed, ToggleButton:pressed, ToggleToolButton:pressed {
    color: rgba(0, 0, 0, 0.63);
    background-color: rgb(255, 170, 0);
    border-bottom: 1px solid rgba(0, 0, 0, 0.073);
}
'''