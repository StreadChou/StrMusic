import AVFoundation
import Tauri
import UIKit

@_cdecl("init_sync_scanner")
public func initSyncScanner() -> Plugin {
    SyncScannerPlugin()
}

private final class SyncScannerPlugin: Plugin {
    @objc func scan(_ invoke: Invoke) {
        AVCaptureDevice.requestAccess(for: .video) { granted in
            DispatchQueue.main.async {
                guard granted else {
                    invoke.resolve(["state": "denied"])
                    return
                }
                guard let host = self.manager.viewController, host.presentedViewController == nil,
                      host.view.window != nil, let scanner = ScannerViewController(invoke: invoke) else {
                    invoke.resolve(["state": "unavailable"])
                    return
                }
                scanner.modalPresentationStyle = .fullScreen
                host.present(scanner, animated: true)
            }
        }
    }
}

private final class ScannerViewController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    private let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "com.stread.strmusic.sync-scanner")
    private lazy var preview = AVCaptureVideoPreviewLayer(session: session)
    private var pending: Invoke?

    init?(invoke: Invoke) {
        super.init(nibName: nil, bundle: nil)
        let output = AVCaptureMetadataOutput()
        guard let camera = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: camera),
              session.canAddInput(input) else { return nil }
        session.addInput(input)
        guard session.canAddOutput(output) else { return nil }
        session.addOutput(output)
        guard output.availableMetadataObjectTypes.contains(.qr) else { return nil }
        output.metadataObjectTypes = [.qr]
        output.setMetadataObjectsDelegate(self, queue: .main)
        pending = invoke
    }

    required init?(coder: NSCoder) { return nil }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        preview.videoGravity = .resizeAspectFill
        view.layer.addSublayer(preview)

        let cancel = UIButton(type: .system)
        cancel.setTitle("取消", for: .normal)
        cancel.setTitleColor(.white, for: .normal)
        cancel.backgroundColor = UIColor.black.withAlphaComponent(0.65)
        cancel.layer.cornerRadius = 10
        cancel.addTarget(self, action: #selector(cancelScan), for: .touchUpInside)
        cancel.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(cancel)
        let guide = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            cancel.leadingAnchor.constraint(equalTo: guide.leadingAnchor, constant: 16),
            cancel.topAnchor.constraint(equalTo: guide.topAnchor, constant: 12),
            cancel.widthAnchor.constraint(equalToConstant: 76),
            cancel.heightAnchor.constraint(equalToConstant: 44)
        ])
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        preview.frame = view.bounds
        if let orientation = view.window?.windowScene?.interfaceOrientation,
           let videoOrientation = AVCaptureVideoOrientation(rawValue: orientation.rawValue) {
            preview.connection?.videoOrientation = videoOrientation
        }
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        queue.async { [session] in session.startRunning() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 90) { [weak self] in
            self?.finish(["state": "timeout"])
        }
    }

    func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput objects: [AVMetadataObject],
                        from connection: AVCaptureConnection) {
        guard let qr = objects.first as? AVMetadataMachineReadableCodeObject,
              let text = qr.stringValue else { return }
        finish(["state": "read", "content": text])
    }

    @objc private func cancelScan() {
        finish(["state": "cancelled"])
    }

    private func finish(_ result: [String: String]) {
        guard let invoke = pending else { return }
        pending = nil
        queue.async { [session] in session.stopRunning() }
        dismiss(animated: true) { invoke.resolve(result) }
    }
}
