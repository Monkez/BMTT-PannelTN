import numpy as np
import pandas as pd
import openpyxl
from openpyxl_image_loader import SheetImageLoader
from glob import glob as gl
import os
import cv2
from PyQt5.QtGui import *
import random
from data.utils.theme import *

def load_folder(folder):
    files = gl(folder+"/*.xlsm")
    datas = []
    lessons = []
    for file in files:
        data = load_lesson_file(file)
        datas.append(data)
        file_name = os.path.basename(file)[:-4]
        lessons.append(file_name)
    return datas, lessons

def float_to_int_check(string):
    try:
        if string[0]!="0":
            a1 = float(string)
            if abs(a1-int(a1))<0.0001:
                a1 = str(int(a1))
            return a1
    except Exception as e:
        pass
    return string
    
def load_lesson_file(file):
    data_practice = []
    df = pd.read_excel(file, "Thực hành", dtype=str)
    pxl_doc = openpyxl.load_workbook(file)
    sheet = pxl_doc["Thực hành"]
    #calling the image_loader
    image_loader = SheetImageLoader(sheet)
    for index, row in df.iterrows():
        question, a1, a2, a3, a4, image = row
        # if index == 0:
            # print(a1, a2, a3, a4)
        a1 = float_to_int_check(a1)
        a2 = float_to_int_check(a2)
        a3 = float_to_int_check(a3)
        a4 = float_to_int_check(a4)
        #get the image (put the cell you need instead of 'A1')
        cell ='F'+str(index+2)
        try:
            image = image_loader.get(cell)
            # image.show()
        except:
            image = None

        data_practice.append({"question": question, "answers": [a1, a2, a3, a4], "image":image})
    data_test = []
    df = pd.read_excel(file, "Kiểm tra")
    pxl_doc = openpyxl.load_workbook(file)
    sheet = pxl_doc["Kiểm tra"]
    image_loader = SheetImageLoader(sheet)
    for index, row in df.iterrows():
        question, a1, a2, a3, a4, image = row
        a1 = float_to_int_check(a1)
        a2 = float_to_int_check(a2)
        a3 = float_to_int_check(a3)
        a4 = float_to_int_check(a4)
        #get the image (put the cell you need instead of 'A1')
        cell ='F'+str(index+2)
        try:
            image = image_loader.get(cell)
        except:
            image = None
        data_test.append({"question": question, "answers": [a1, a2, a3, a4],  "image":image})

    return {"Practice":data_practice, "Test":data_test}

def style_text(text):
    sb = '''<span style=" vertical-align:sub;">'''
    ss = '''<span style=" vertical-align:super;">'''
    e = '''</span>'''

    text = text.replace("<l>", sb)
    text = text.replace("<h>", ss)
    text = text.replace("<b>", '<span  style=" font-weight:bold;">')
    text = text.replace("<i>", '<span style=" font-style:italic;">')
    text = text.replace("</>", e)

    text_out = ""
    ps = text.split("\n")
    for p in ps:
        if p[:2] == "><":
            text_out += '''<p align="center"><span style=" font-size:'''+ str(question_font_size)+ '''pt;">''' + p[2:] + "</span></p>"
        else:
            text_out += '''<p><span style=" font-size:'''+ str(question_font_size)+ '''pt;">''' + p + "</span></p>"
    return text_out

def fill_text_analysis(text):
    question = text
    splits = question.split("#")
    line_edits = []
    text_out = splits[0]
    if len(splits)>1:
        stt=1
        while stt<len(splits)-1:
            answer, answer_type = splits[stt].split("&")
            line_edits.append([answer, answer_type])
            text_out += '<b>(' +str(len(line_edits))+ ')</b>'
            stt+=1
            text_out+=splits[stt]
            stt+=1
    question = style_text(text_out)
    return question, line_edits

def preprocess_question(data):
    try:
        question, line_edits = fill_text_analysis(data['question'])
        pixmap = None
        if data['image'] is not None:
            input_image = np.array(data['image'].convert('RGB'))
            # print(input_image.shape)
            if len(input_image.shape)==2:
                # print("gray")
                input_image = cv2.cvtColor(input_image, cv2.COLOR_GRAY2RGB)
            if len(input_image.shape) == 3 and input_image.shape[-1] == 4:
                # print("Transparent")
                input_image = cv2.cvtColor(input_image, cv2.COLOR_RGBA2RGB)
            # print(input_image.shape)
            H, W = input_image.shape[:2]
            rh = 300/H
            rw = 540/W
            if rh>1 and rw>1:
                rmin = min(rh, rw)
                input_image = cv2.resize(input_image, (int(rmin*W), int(rmin*H)))
            H, W = input_image.shape[:2]
            # input_image = cv2.resize(input_image, (input_image.shape[1]*2, input_image.shape[0]*2))
            height, width, channels = input_image.shape
            bytesPerLine = channels * width
            qImg = QImage(input_image.data, width, height, bytesPerLine, QImage.Format_RGB888)
            pixmap = QPixmap.fromImage(qImg)

        answers = []
        for i in range(4):
            answer_text = str(data['answers'][i])
            if answer_text != 'nan':
                answers.append(answer_text)
        indexs = list(range(len(answers)))

        for i, answer in enumerate(answers):
            if answer[0]=='#':
                indexs.remove(i)
        random.shuffle(indexs)

        for i, answer in enumerate(answers):
            if answer[0]=='#':
                indexs.insert(len(indexs), i)

        shuffe_answers = []
        correct_ans = 0
        for stt, i in enumerate(indexs):
            ans = answers[i]
            if ans[0] == "#":
                ans = ans[1:]
            answer_splits = ans.split("\n")
            answer = answer_splits[0]
            answer_hint = answer_splits[1] if len(answer_splits)==2 else ""
            shuffe_answers.append([answer, answer_hint])
            if i == 0:
                correct_ans = stt
        line_edit_out = []
        for line_edit in line_edits:
            if line_edit[1][:3]=="num":
                line_edit_out.append([float(line_edit[0]), 'num', float(line_edit[1][4:])])
            else:
                line_edit_out.append(line_edit)
        return question, pixmap, line_edit_out, shuffe_answers, correct_ans
    except Exception as e:
        print(e)
        return "Định dạng trang bị lỗi", None, [], [], 0

if __name__ == "__main__":
    load_lesson_file("Lessons/Panel1_v2.xlsm")