import AppKit
import PDFKit

// 신문 제목을 좁은 지면에 조판하고 PDFKit이 돌려준 실제 문자열을 기록한다.
let font = NSFont.systemFont(ofSize: 12)
let paragraph = NSMutableParagraphStyle()
paragraph.lineBreakMode = .byCharWrapping
while let line = readLine() {
    autoreleasepool {
        let data = NSMutableData()
        var page = CGRect(x: 0, y: 0, width: 144, height: 240)
        let pdf = CGContext(consumer: CGDataConsumer(data: data)!, mediaBox: &page, nil)!
        pdf.beginPDFPage(nil)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(cgContext: pdf, flipped: false)
        (line as NSString).draw(with: page.insetBy(dx: 8, dy: 8), options: [.usesLineFragmentOrigin],
                                attributes: [.font: font, .paragraphStyle: paragraph])
        NSGraphicsContext.restoreGraphicsState()
        pdf.endPDFPage()
        pdf.closePDF()
        let text = PDFDocument(data: data as Data)!.page(at: 0)!.string ?? ""
        print(Data(text.utf8).base64EncodedString())
        fflush(stdout)
    }
}
