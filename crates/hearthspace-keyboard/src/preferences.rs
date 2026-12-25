use hearthspace_ipc::keyboard::{self, Operation, Snapshot};
use hearthspace_keyboard_engine::{Controller, prediction::Predictor};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    sync::{mpsc, oneshot},
};

type Request = (Operation, oneshot::Sender<Snapshot>);

pub(super) fn listen() -> mpsc::Receiver<Request> {
    let (sender, receiver) = mpsc::channel(1);
    tokio::spawn(async move {
        if let Err(error) = serve(sender).await {
            eprintln!("Keyboard preferences unavailable: {error}");
        }
    });
    receiver
}
async fn serve(sender: mpsc::Sender<Request>) -> io::Result<()> {
    let socket = keyboard::listen()?;
    socket.set_nonblocking(true)?;
    let listener = UnixListener::from_std(socket)?;
    loop {
        tokio::select! {
            _=sender.closed()=>return Ok(()),
            result=listener.accept()=>{
                let (stream,_)=result?;
                let _=tokio::time::timeout(Duration::from_millis(400),exchange(stream,&sender)).await;
            }
        }
    }
}
async fn exchange(mut stream: UnixStream, sender: &mpsc::Sender<Request>) -> io::Result<()> {
    if !keyboard::same_user(stream.peer_cred()?.uid()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut line = Vec::new();
    loop {
        let byte = stream.read_u8().await?;
        if byte == b'\n' {
            break;
        }
        if line.len() == 64 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        line.push(byte);
    }
    let operation = serde_json::from_slice(&line)?;
    let (reply, response) = oneshot::channel();
    sender
        .send((operation, reply))
        .await
        .map_err(|_| io::ErrorKind::BrokenPipe)?;
    let mut line = serde_json::to_vec(&response.await.map_err(|_| io::ErrorKind::BrokenPipe)?)?;
    line.push(b'\n');
    stream.write_all(&line).await
}

pub(super) fn apply(
    controller: &mut Controller,
    predictor: &mut Predictor,
    operation: Operation,
) -> Snapshot {
    match operation {
        Operation::SmartTaps(enabled) => controller.set_smart_taps(enabled),
        Operation::Learn(enabled) if predictor.learning() != enabled => predictor.toggle_learning(),
        Operation::Forget => predictor.forget(),
        _ => {}
    }
    Snapshot {
        smart_taps: !controller.panel.fixed_targets,
        learning: predictor.learning(),
        futo: controller.encoder_active(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn requests_return_only_confirmed_preferences() {
        let mut controller = Controller::default();
        let mut predictor = Predictor::default();
        for (operation, learning, smart_taps) in [
            (Operation::Read, false, true),
            (Operation::Learn(true), true, true),
            (Operation::Learn(true), true, true),
            (Operation::Forget, true, true),
            (Operation::SmartTaps(false), true, false),
            (Operation::Learn(false), false, false),
        ] {
            let (mut client, server) = UnixStream::pair().unwrap();
            let (sender, mut receiver) = mpsc::channel(1);
            let task = tokio::spawn(async move { exchange(server, &sender).await });
            client
                .write_all(format!("{}\n", serde_json::to_string(&operation).unwrap()).as_bytes())
                .await
                .unwrap();
            let (op, reply) = receiver.recv().await.unwrap();
            assert_eq!(operation, op);
            reply
                .send(apply(&mut controller, &mut predictor, op))
                .unwrap();
            task.await.unwrap().unwrap();
            let mut line = String::new();
            client.read_to_string(&mut line).await.unwrap();
            assert_eq!(
                serde_json::from_str::<Snapshot>(&line).unwrap(),
                Snapshot {
                    learning,
                    smart_taps,
                    futo: false
                }
            );
        }
    }

    #[tokio::test]
    async fn malformed_or_oversized_messages_cannot_issue_a_command() {
        for packet in [b"{\"Text\":\"hello\"}\n".as_slice(), &[b'x'; 65]] {
            let (mut client, server) = UnixStream::pair().unwrap();
            let (sender, mut receiver) = mpsc::channel(1);
            client.write_all(packet).await.unwrap();
            assert!(exchange(server, &sender).await.is_err());
            assert!(receiver.try_recv().is_err());
        }
    }
}
