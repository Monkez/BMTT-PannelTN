import sys
from PyQt5.QtCore import *
from PyQt5.QtCore import pyqtProperty
from PyQt5.QtWidgets import *
from PyQt5 import QtCore
from PyQt5 import uic
from PyQt5 import QtGui
from PyQt5.QtGui import *
from PyQt5.QtWidgets import QStyledItemDelegate, QWidget
from functools import partial
from pandas import read_excel
import config as cf
import numpy as np
import pandas as pd
from datetime import datetime
import os
import serial 
import serial.tools.list_ports
from datetime import datetime
from data.utils.panel_config import panels
from data.utils.load_lesson import *
from data.utils.theme import *
from data.utils.serial_funtion import *
from data.utils.serial_funtion import DATA_BAUDRATE

test_start_dialog = uic.loadUiType("data/assets/test_start.ui")[0]
test_quit_dialog = uic.loadUiType("data/assets/test_quit.ui")[0]
jump_page_dialog = uic.loadUiType("data/assets/jump_page.ui")[0]

def AWGNChannel(message, SNRdB):
    out = ""
    for c in message:
        c = int(c)*2-1
        No = 10**(-SNRdB/20)/np.sqrt(2)
        n = np.random.randn()*No
        r = c + n
        s = np.sign(r)
        if s<0:
            out+="0"
        else:
            out+="1"
    return out

class TestStartWindow(QDialog, test_start_dialog):
    def __init__(self, parent=None):
        super().__init__(parent)
        self.setupUi(self)
        self.setWindowFlags(Qt.FramelessWindowHint)
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.start = False
        self.close_btn.clicked.connect(self.close_btn_click)
        self.start_btn.clicked.connect(self.start_btn_click)


    def close_btn_click(self):
        self.close()

    def start_btn_click(self):
        self.start = True
        self.close()


class TestQuitWindow(QDialog, test_quit_dialog):
    def __init__(self, parent=None):
        QDialog.__init__(self, parent)
        self.setupUi(self)
        self.setWindowFlags(Qt.FramelessWindowHint)
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.quit = False
        self.close_btn.clicked.connect(self.close_btn_click)
        self.start_btn.clicked.connect(self.start_btn_click)
        
    def close_btn_click(self):
        self.close()

    def start_btn_click(self):
        self.quit = True
        self.close()

class JumpPage(QDialog, jump_page_dialog):
    def __init__(self, parent=None):
        QDialog.__init__(self, parent)
        self.setupUi(self)
        self.setWindowFlags(Qt.FramelessWindowHint)
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.quit = False
        self.ok_btn.clicked.connect(self.close)
        

login_dialog = uic.loadUiType("data/assets/login_dialog.ui")[0]
class LoginWindow(QDialog, login_dialog):
    def __init__(self, parent=None):
        QDialog.__init__(self, parent)
        self.setupUi(self)
        self.setWindowIcon(QtGui.QIcon('data/files/logo.png'))
        self.setWindowFlags(Qt.FramelessWindowHint)
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.login = False
        self.name = None
        self.password = None
        self.panel_names = [panel['name'] for panel in panels]
        self.ComboBoxPanel.addItems(self.panel_names)
        self.panel_id = 0
        self.close_btn.clicked.connect(self.close_btn_click)
        self.login_btn.clicked.connect(self.login_btn_click)

    def close_btn_click(self):
        self.close()

    def login_btn_click(self):
        self.login = True
        self.name = self.name_edit.text()
        self.password = self.pass_edit.text()
        self.panel_id = self.ComboBoxPanel.currentIndex()
        self.close()

class HistoryWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        uic.loadUi("data/assets/history.ui", self)
        self.setWindowTitle("Kết quả bài kiểm tra")

class CustomTableModel(QStandardItemModel):
    def data(self, index, role=Qt.DisplayRole):
        if role == Qt.TextAlignmentRole:
            if index.column() != -1:
                return Qt.AlignCenter
            else:
                return Qt.AlignLeft | Qt.AlignVCenter

        return super().data(index, role)
    

class MainWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        uic.loadUi("data/assets/main.ui", self)
        self.setWindowIcon(QtGui.QIcon('data/assets/logo.png'))
        dlg = LoginWindow()
        if ( not dlg.exec_() ):  # in C++, this would be dlg->exec()
           login, self.name, self.password, self.panel_index = dlg.login, dlg.name, dlg.password, dlg.panel_id
           if not login:
               sys.exit(0)
        self.name_label.setText(self.name)

        if self.name == "":
            self.name = "No Name"
        self.name_label.setText(self.name)

        self.master = False
        if self.name == "BMTT" and self.password == "2023":
            self.master = True  
        else:
            self.menuL_ch_s.setEnabled(False)
        self.menuL_ch_s.aboutToShow.connect(self.show_history_data)

        self.panel_name =  panels[self.panel_index]["name"]
        self.max_test_question = panels[self.panel_index]["max_test_question"]
        # Set Panel info
        self.setWindowTitle("Phần mềm Panel "+ self.panel_name)
        self.bottom_label.setText("                                                        PHẦN MỀM PANEL "+ panels[self.panel_index]["name"].upper()+ " - BỘ MÔN THÔNG TIN - KHOA VÔ TUYẾN ĐIỆN TỬ")
        for hide_frame in panels[self.panel_index]['hide_elements']:
            eval("self."+hide_frame+".hide()")
        self.lessons, self.lesson_names  = load_folder("data/lessons/"+panels[self.panel_index]['lesson'])
        self.ser = None
        ports = serial.tools.list_ports.comports()
        for port, desc, hwid in sorted(ports):
            match = False
            for supported_port in name_ports:
                if desc.startswith(supported_port):
                    match = True
                    self.ser = serial.Serial(port, baudrate=DATA_BAUDRATE)
                    print("Connected to:", desc)
                    self.name_label.setStyleSheet('''background-color: rgb(25, 230, 25);
                                                        border-radius: 5;;
                                                        color: rgb(255, 255, 255);''')
                    break
            if match:
                break
        
        self.list_lessons.setWordWrap(True)
        self.list_lesson_indexs = []
        for lesson_name in self.lesson_names:
            item = QListWidgetItem(lesson_name)
            font = QFont("Arial", lesson_list_font_size)
            item.setFont(font)
            self.list_lessons.addItem(item)
            self.list_lesson_indexs.append({"Lesson": self.lesson_names.index(lesson_name), "Page":1})
            text_file = "data/lessons/"+panels[self.panel_index]['lesson']+"/"+lesson_name+"txt"
            if os.path.exists(text_file):
                f = open(text_file, encoding='utf-8', mode="r")
                lines   = f.readlines()
                for line in lines:
                    line_arr = line.split("-")
                    item = QListWidgetItem("   "+ line_arr[0])
                    font = QFont("Arial", lesson_list_font_size-1)
                    item.setFont(font)
                    self.list_lessons.addItem(item)
                    self.list_lesson_indexs.append({"Lesson": self.lesson_names.index(lesson_name), "Page":int(line_arr[1])})

        self.current_lesson_index = 0

        try:
            self.history = np.load("data/saving/his.npy")
        except:
            self.history = np.array([["No", "Lesson Unknown", 0, 0, 0, 0] for i in range(100)]).astype('U256')

        try:
            if self.name!="No Name":
                self.save = np.load("data/saving/" + self.panel_name + self.name+self.password+".npy", allow_pickle=True)
            else:
                self.save =np.zeros(len(self.lesson_names))
        except Exception as e:
            self.save =np.zeros(len(self.lesson_names))


        #Tool page
        self.bit_inputs = {
            "poly": np.zeros(16, np.uint8),
            "message": np.zeros(32, np.uint8),
            "crc":np.zeros(16, np.uint8)
        }

        self.bit_input_listwidgets = {
            # "poly": self.crc16_poly_list_widget,
            "message": self.crc16_message_list_widget,
            # "crc":self.crc16_CRC_list_widget
        }
        self.create_bit_input(self.crc16_message_list_widget, 32, "message")
        self.send_crc_mess_btn.clicked.connect(self.send_crc_message)

        self.syndrome_btns = []
        for i in range(7):
            row = []
            for j in range(3):
                eval("row.append(self.s"+str(i+1)+str(j+1)+")")
                eval("self.s"+str(i+1)+str(j+1)+".clicked.connect(partial(self.syndrome_btn_click," +str(i)+","+str(j)+"))")
            self.syndrome_btns.append(row)

        
        # Current state
        self.current_lesson  = 0
        self.practice_current_page = 0
        self.test_current_page = 0
        self.load_lesson(self.current_lesson)
        self.show_question()

        # Button function
        self.list_lessons.itemClicked.connect(self.lesson_clicked)
        self.n_btn.clicked.connect(self.next_btn_click)
        self.p_btn.clicked.connect(self.back_btn_click)
        self.awgn_btn.clicked.connect(self.awgn_channel)

        self.switchs = [self.SwitchButton1, self.SwitchButton2, self.SwitchButton3]
        for i, switch in enumerate(self.switchs):
            switch.checkedChanged.connect(partial(self.switch_button_changed, i))

        # TTS1 buttons
        self.TTS1_buttons = [self.CM6_btn, self.CM7_btn, self.VCC_AMP_btn, self.CM10_btn, self.VCC_PLL_btn, self.TRANS_MAT_btn, self.REC_AM1_btn,
                                self.REC_AM2_btn, self.LCC_CAP_btn, self.REC_SSB_btn, self.S5_btn, self.PCM13_btn, self.PCM17_btn, self.PCM18_btn, 
                                self.PCM19_btn, self.PTM_btn, self.PTM14_btn, self.PTM15_btn, self.PTM24_btn, self.PTM32_btn, self.PAM_PTM9_btn, self.PAM_PTM10_btn,
                                self.PAM_PTM22_btn, self.PAM_PTM23_btn, self.CHANNEL6_btn, self.CHANNEL7_btn, self.CHANNEL8_btn, self.CHANNEL30_btn]    
        
        for button in self.TTS1_buttons:
            print("Button:", button.text())
            button.clicked.connect(partial(self.TTS1_CM_clicked, button))

        # TTS1 radio buttons
        self.TTS1_radio_buttons = [self.fs0_btn, self.fs2_btn, self.fs4_btn, self.fs8_btn, self.fs16_btn]
        for stt, button in enumerate(self.TTS1_radio_buttons):
            button.clicked.connect(partial(self.TTS1_radio_clicked, TTS1_RAIDO_BUTTONS[stt]))

    def TTS1_radio_clicked(self, mess):
        print("Send:", mess)
        if self.ser:
            self.ser.write(mess.encode())

    def TTS1_CM_clicked(self, button):
        name = button.text()
        print("Button clicked:", name)
        value, key = TTS1_BUTTONS[name]["value"], TTS1_BUTTONS[name]["key"]
        if value == 0:
            mess = key
            TTS1_BUTTONS[name]["value"] = 1
            button.setStyleSheet(ACTIVTE_STYLE_BUTTON)
        else:
            mess = key.upper()
            TTS1_BUTTONS[name]["value"] = 0
            button.setStyleSheet(DEACTIVTE_STYLE_BUTTON)
        print("Send:", mess)
        if self.ser:
            self.ser.write(mess.encode())

    def awgn_channel(self):
        mess = self.awgn_mess.text()
        snrdb = int(self.srn_db.text())
        mess_out = AWGNChannel(mess, snrdb)
        self.awgn_out.setText(mess_out)
        
    def load_lesson(self, index):
        self.testing = False
        self.practice_lesson_datas = self.lessons[index]["Practice"]
        self.test_lesson_datas = self.lessons[index]["Test"]
        self.practice_current_page = 0
        # self.load_practice_question(0)
        self.lesson_title.setText(self.lesson_names[index])
        self.current_lesson = index

    def lesson_clicked(self, item):
        if self.testing:
            confirm = self.stop_test()
            if confirm:
                index = self.list_lessons.row(item)
                self.current_lesson = self.list_lesson_indexs[index]["Lesson"] 
                self.load_lesson(self.current_lesson)
                self.practice_current_page = self.list_lesson_indexs[index]["Page"] - 1
                self.show_question()
                self.current_lesson_index = index
        else:
            index = self.list_lessons.row(item)
            if self.list_lesson_indexs[index]["Page"] <= self.save[self.list_lesson_indexs[index]["Lesson"]]+1:
                self.current_lesson = self.list_lesson_indexs[index]["Lesson"] 
                self.load_lesson(self.current_lesson)
                self.practice_current_page = self.list_lesson_indexs[index]["Page"] - 1
                self.n_btn.setText("Trang sau")
                self.show_question()
                self.current_lesson_index = index
            else:
                w = JumpPage()
                if (not w.exec_() ):
                    self.list_lessons.setCurrentRow(self.current_lesson_index)
                

    def clearLayout(self, layout):
        if layout is not None:
            while layout.count():
                item = layout.takeAt(0)
                widget = item.widget()
                if widget is not None:
                    widget.deleteLater()
                else:
                    self.clearLayout(item.layout())

    def show_question(self):
        show_answer = False
        if self.master or (not self.testing and self.save[self.current_lesson]>= self.practice_current_page):
            show_answer = True
        self.current_practice_answer = -1
        if not self.testing:
            data  = self.practice_lesson_datas[self.practice_current_page]
            question, pixmap, line_edit_out, shuffe_answers, correct_ans = preprocess_question(data=data)
        else:
            question, pixmap, line_edit_out, shuffe_answers, correct_ans = self.current_test_datas[self.test_current_page]
        
        self.correct_answer = correct_ans
        self.current_practice_line_edits = line_edit_out
        self.current_practice_answer = -1
        self.current_hint = "Hãy họn đáp án đúng để sang trang sau!"
        self.hint_frame.hide()
        image_label = self.question_image
        self.question_text.setText(question)
        if pixmap is not None:
            image_label.setPixmap(pixmap)
            self.image_frame.show()
        else:
            image_label = self.image_frame.hide()

        self.question_type = 0
        if len(line_edit_out)==0 and len(shuffe_answers) ==0:
            self.question_title.hide()
            self.answer_frame.hide()
        else:
            self.question_title.show()
            self.answer_frame.show()
            answer_layout = self.answer_layout
            self.clearLayout(answer_layout)

            if len(line_edit_out)>0:
                for stt, line_edit in enumerate(line_edit_out):
                    print(line_edit)
                    widget = uic.loadUi("data/assets/str_line_edit.ui")
                    widget.stt_label.setText("("+str(stt+1)+")")
                    if self.testing:
                        widget.answer_input.textChanged.connect(partial(self.update_student_test_answer, stt))
                    answer_layout.addWidget(widget)
                    if show_answer:
                        widget.answer_input.setText(str(line_edit[0]))
                self.question_type = 1

            else:
                self.question_type = 2
                prefs = ['A. ', 'B. ', 'C. ', 'D. ']
                self.choice_buttons = []
                for i in range(len(shuffe_answers)):
                    answer = shuffe_answers[i][0]
                    answer_hint = shuffe_answers[i][1]
                    widget = uic.loadUi("data/assets/multiple_choise_ui.ui")
                    widget.text.setText(style_text(prefs[i] +answer))
                    widget.answer_rbtn.clicked.connect(partial(self.one_choice_selected, i, answer_hint))
                    widget.text.mousePressEvent = partial(self.one_choice_selected_label, i, answer_hint)
                    answer_layout.addWidget(widget)
                    self.choice_buttons.append(widget.answer_rbtn)
                    if show_answer and i == correct_ans:
                        widget.answer_rbtn.setChecked(True)
                        self.current_practice_answer = i

            
        
        if not self.testing:
            self.page_number_btn.setText("Trang " + str(self.practice_current_page+1)+"/"+str(len(self.practice_lesson_datas)))
        else:
            self.page_number_btn.setText("Trang " + str(self.test_current_page+1)+"/"+str(len(self.current_test_datas)))
    
    def one_choice_selected(self, index, hint):
        if self.testing:
            self.student_test_answers[self.test_current_page] = [index]
        self.current_hint = hint
        self.current_practice_answer = index
        for stt, button in enumerate(self.choice_buttons):
            if stt != index:
                button.setChecked(False)

    def one_choice_selected_label(self, index, hint, event):
        if self.testing:
            self.student_test_answers[self.test_current_page] = [index]
        self.current_hint = hint
        self.current_practice_answer = index
        for stt, button in enumerate(self.choice_buttons):
            if stt != index:
                button.setChecked(False)
            else:
                button.setChecked(True)

    def update_student_test_answer(self, stt):
        self.student_test_answers[self.test_current_page][stt] = self.test_answer_layout.itemAt(stt).widget().answer_input.text()

    def show_next_question(self):
        if not self.testing:
            if self.practice_current_page-1>self.save[self.current_lesson]:
                self.save[self.current_lesson] = self.practice_current_page-1
            if self.practice_current_page < len(self.practice_lesson_datas)-1:
                self.practice_current_page +=1
                self.show_question()
                if self.practice_current_page == len(self.practice_lesson_datas)-1:
                    if len(self.test_lesson_datas) > 0:
                        self.n_btn.setText("Làm bài kiểm tra")
                else:
                    self.n_btn.setText("Trang sau")
            if self.name != "":
                np.save("data/saving/"+ self.panel_name + self.name + self.password+".npy", self.save)
        else:
            if self.test_current_page < len(self.current_test_datas)-1:
                    self.test_current_page +=1
                    self.show_question()
                    if self.test_current_page ==len(self.current_test_datas)-1:
                        self.n_btn.setText("Kết thúc kiểm tra")

    
    def next_btn_click(self):
        # if self.testing:
        #     print(self.student_test_answers)
        if self.n_btn.text() == "Làm bài kiểm tra":
            self.start_test()

        elif self.n_btn.text() == "Kết thúc kiểm tra":
            self.stop_test()

        else:
            if not self.testing:
                if self.question_type == 0: # Construction
                    self.show_next_question()
                elif self.question_type == 1: # Line edit choice question
                    correct = True
                    for stt, line in enumerate(self.current_practice_line_edits):
                        student_text = self.answer_layout.itemAt(stt).widget().answer_input.text()
                        if len(line)==2:
                            if line[0]!= student_text:
                                correct = False
                        else:
                            student_answer = 0
                            try:
                                student_answer = float(student_text)
                            except:
                                pass
                            if line[0]- line[2]>  student_answer or line[0] + line[2]< student_answer:
                                correct = False
                    if correct:
                        self.show_next_question()
                    else:
                        self.hint.setText("Đáp án sai, hãy kiểm tra lại!")
                        self.hint_frame.show()

                else: # Multiple choice question
                    if self.correct_answer == self.current_practice_answer:
                        self.show_next_question()
                    else:
                        if self.current_practice_answer>-1:
                            answer_widget = self.answer_layout.itemAt(self.current_practice_answer).widget()
                            answer_widget.setStyleSheet("color: rgb(255, 0, 0);")
                        
                        if self.current_hint == "":
                            self.current_hint = "Đáp án sai, hãy kiểm tra lại!"
                        self.hint.setText(self.current_hint)
                        self.hint_frame.show()
            else:
                self.show_next_question()

    def back_btn_click(self):
        if not self.testing:
            if self.practice_current_page > 0:
                self.practice_current_page -=1
                self.show_question()

        else:
            if self.test_current_page > 0:
                self.test_current_page -=1
                self.show_question()

    def start_test(self):
        test_start_wd = TestStartWindow()
        if ( not test_start_wd.exec_() ):
            start = test_start_wd.start
            if start:
                self.n_btn.setText("Trang sau")
                num_of_questions = min(self.max_test_question, len(self.test_lesson_datas))
                self.num_of_questions = num_of_questions
                self.correct_test_answers = [ [-2] for i in range(num_of_questions)]
                self.student_test_answers = [ [-1] for i in range(num_of_questions)]
                random_indexs = np.random.permutation(len(self.test_lesson_datas))
                self.current_test_datas = []
                for stt, question_index in enumerate(random_indexs[:num_of_questions]):
                    data = self.test_lesson_datas[question_index]
                    processed_data = preprocess_question(data)
                    question, pixmap, line_edit_out, shuffe_answers, correct_ans = processed_data
                    if len(line_edit_out) >0:
                        self.correct_test_answers[stt] = line_edit_out
                    else:
                        self.correct_test_answers[stt] = [correct_ans]
                    self.current_test_datas.append(processed_data)
                self.test_current_page = 0
                self.testing = True
                now = datetime.now()
                date_time = now.strftime("%m/%d/%Y, %H:%M:%S")
                print("Start test at:",date_time)
                self.start_test_time = date_time
                self.show_question()

    def stop_test(self):
        test_quit_wd = TestQuitWindow()
        if ( not test_quit_wd.exec_() ):
            quit = test_quit_wd.quit
            if quit:
                now = datetime.now()
                date_time = now.strftime("%m/%d/%Y, %H:%M:%S")
                print("Stop test at:",date_time)
                self.stop_test_time = date_time
                score = 0
                for i in range(self.num_of_questions):
                    correct = True
                    correct_answer = self.correct_test_answers[i]
                    if isinstance(correct_answer[0], list):
                        for j in range(len(correct_answer)):
                            print(correct_answer)
                            if len(correct_answer[j])==2:
                                if correct_answer[j][0]!= self.student_test_answers[i][j]:
                                    correct = False
                            else:
                                student_answer = 0
                                try:
                                    student_answer = float(self.student_test_answers[i][j])
                                except:
                                    pass
                                if correct_answer[j][0]- correct_answer[j][2]>  student_answer or correct_answer[j][0] + correct_answer[j][2]< student_answer:
                                    correct = False
                    else:
                        if correct_answer[0] != self.student_test_answers[i][0]:
                            correct = False
                    if correct:
                        score+=1
                        print(self.correct_test_answers[i], self.student_test_answers[i], "Correct")
                    else:
                        print(self.correct_test_answers[i], self.student_test_answers[i], "Failed")

                print("num_of_questions:", self.num_of_questions)
                print("Final score:", score)
                print("Lesson:", self.panel_name+ "-" + self.lesson_names[self.current_lesson])
                this_record = [self.name, self.panel_name+ "-" + self.lesson_names[self.current_lesson], self.start_test_time, self.stop_test_time, score, self.num_of_questions]
                self.history[1:] = self.history[0:-1].copy()
                self.history[0] = this_record
                print("this_record:", this_record)
                print("history:", self.history[0])
                np.save("data/saving/his.npy", self.history)
                self.test_current_page = 0
                self.practice_current_page = 0
                self.testing = False
                self.n_btn.setText("Trang sau")
                self.show_question()
                return True
            else:
                return False

    def show_history_data(self):
        self.w = HistoryWindow()
        names = []
        lessons = []
        start_times = []
        stop_times = []
        scores = []
        num_of_questions = []
        for record in self.history:
            name = record[0]
            if name!="No":
                names.append(name)
                less = record[1]
                if len(less) >60:
                    less = less[:60]+"..."
                lessons.append(less)
                start_times.append(record[2])
                stop_times.append(record[3])
                scores.append(record[4])
                num_of_questions.append(record[5])

        headers = [
            "Tên học viên",
            "Bài học:",
            "Bắt đầu",
            "Kết thúc",
            "Trả lời đúng",
            "Số câu hỏi:"
        ]
        
        data_dict = {
            headers[0]:names,
            headers[1]:lessons,
            headers[2]: start_times,
            headers[3]: stop_times,
            headers[4]: scores,
            headers[5]: num_of_questions
        }
        print("dict:", data_dict)
        data = pd.DataFrame(data_dict)
        model = CustomTableModel()
        # Set the model to the table view
        self.w.TableView.setModel(model)
        # Add some sample data to the model
        size_cal = []
        model.setHorizontalHeaderLabels(headers)
        for col in range(len(headers)):
            max_length = 0
            for row, index in enumerate(names):
                value = data.iloc[row, col]
                val = str(value)
                if len(val)>max_length:
                    max_length = len(val)
                item = QStandardItem(val)
                model.setItem(row, col, item)
            size_cal.append(max_length)
        size_cal = np.array(size_cal)
        size_cal = size_cal*10+10
        for i in range(len(headers)):
            self.w.TableView.setColumnWidth(i, int(size_cal[i]))
        cf.export_btn_mode = 0
        self.w.TableView.setCurrentIndex(model.index(0, 0))
        self.w.copy_btn.clicked.connect(partial(self.copy_to_clipboad, data))
        self.w.export_btn.clicked.connect(partial(self.save_file, data))
        self.w.show()

    def copy_to_clipboad(self, data):
        data.to_clipboard(index=False)

    def save_file(self, data):
        if cf.export_btn_mode == 0:
            name = QFileDialog.getSaveFileName(self, 'Save File', "", "Excel file(*.xlsx)")[0]
            
            writer = pd.ExcelWriter(name, engine='xlsxwriter', datetime_format='dd/mm/yy')
            data.to_excel(writer, sheet_name="Sheet1", index=False, na_rep='NaN')
            workbook = writer.book
            centre_format_wb = workbook.add_format({'align': 'center', 'valign': 'vcenter'})
            left_format_wb = workbook.add_format({'align': 'left', 'valign': 'vcenter'})

            for column in data:
                column_width = max(data[column].astype(str).map(len).max(), len(column))
                col_idx = data.columns.get_loc(column)
                if col_idx!=1:
                    writer.sheets["Sheet1"].set_column(col_idx, col_idx, column_width, centre_format_wb)
                else:
                    writer.sheets["Sheet1"].set_column(col_idx, col_idx, column_width, left_format_wb)
            writer.close()
            cf.name = name
            self.w.export_btn.setText("View Output File")
            cf.export_btn_mode = 1
        else:
            os.startfile(cf.name)
        self.w.activateWindow()

    def create_bit_input(self, list_widget, bit_nums, name):
        list_widget.setSpacing(0)
        for i in range(bit_nums):
            bit_input = uic.loadUi("data/assets/bit_input.ui")
            bit_input.label.setText(str(i+1))
            bit_input.button.clicked.connect(partial(self.bit_change_clicked, i, name, bit_input.button))
            item = QListWidgetItem(list_widget)
            list_widget.setItemWidget(item, bit_input)
            item.setSizeHint(QSize(38, 62))
            list_widget.addItem(item)

    def bit_change_clicked(self, index, name, button):
        self.bit_inputs[name][index] = 1- self.bit_inputs[name][index]
        button.setText(str(self.bit_inputs[name][index]))
        if self.bit_inputs[name][index]:
            button.setStyleSheet(bit_button_style_on)
        else:
            button.setStyleSheet(bit_button_style_off)

    def send_crc_message(self):
        mess0 = "#"
        for bit in self.bit_inputs["message"]:   
            mess0+=str(bit)
        mess0+="$"
        mess = ""
        for i in range(len(mess0)):
            mess += mess0[len(mess0)-i-1]
        print("Send bits: ", mess)
        try:
            self.ser.write(mess.encode())
        except:
            print("Can not send message, please check the connection!")

    def set_switch(self, switch_name, value):
        # mess = "002-"+switch_name+"-"+str(value)
        try:
            mess = COMMAND_TABLE[switch_name] if value==1 else COMMAND_TABLE[switch_name].upper()
            print("Send: ", switch_name, mess)
            self.ser.write(mess.encode())
        except:
            print("Can not set Switch, please check the connection!")

    def switch_button_changed(self, stt):
        value = self.switchs[stt].isChecked()
        switch_name = "K"+str(stt+1)
        self.set_switch(switch_name, value)

    def syndrome_btn_click(self, i, j):
        value = int(self.syndrome_btns[i][j].text())
        new_value = 1 - value
        self.syndrome_btns[i][j].setText(str(new_value))
        s = str(i+1)+str(j+1)
        print("s:", s)
        switch_name = "K"+ str(SYMDROME_TABLE[s])
        self.set_switch(switch_name, new_value)
    

if __name__ == "__main__":
    QApplication.setHighDpiScaleFactorRoundingPolicy(Qt.HighDpiScaleFactorRoundingPolicy.PassThrough)
    QApplication.setAttribute(Qt.AA_EnableHighDpiScaling)
    QApplication.setAttribute(Qt.AA_UseHighDpiPixmaps)
    app = QApplication(sys.argv)
    main_window = MainWindow()
    main_window.showMaximized()
    sys.exit(app.exec_())


