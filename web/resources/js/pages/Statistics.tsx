import { DoorOpen, UserRound, Users } from 'lucide-react';
import type { ReactNode } from 'react';
import { Card, CardBody, Col, Row, Table } from 'reactstrap';

import Layout from '../components/Layout';

interface Now {
    players: number;
    lobbies: number;
    lobbyPlayers: number;
}

interface Day {
    day: string;
    players: number;
    peakPlayers: number;
    signIns: number;
    lobbies: number;
    newAccounts: number;
}

function Tile({ label, value, icon }: { label: string; value: number; icon: ReactNode }) {
    return (
        <Col xs="12" sm="4">
            <Card className="h-100">
                <CardBody>
                    <div className="d-flex align-items-center gap-2 small text-secondary">
                        {icon}
                        {label}
                    </div>
                    <div className="display-6">{value}</div>
                </CardBody>
            </Card>
        </Col>
    );
}

export default function Statistics({ now, days }: { now: Now | null; days: Day[] }) {
    return (
        <Layout title="Statistics">
            <Row className="g-2 mb-4">
                <Tile label="Players online" value={now?.players ?? 0} icon={<UserRound size={16} aria-hidden />} />
                <Tile label="Open lobbies" value={now?.lobbies ?? 0} icon={<DoorOpen size={16} aria-hidden />} />
                <Tile
                    label="Players in lobbies"
                    value={now?.lobbyPlayers ?? 0}
                    icon={<Users size={16} aria-hidden />}
                />
            </Row>
            <h2 className="h5">Last 30 days</h2>
            <Table size="sm" responsive className="text-end">
                <thead>
                    <tr>
                        <th scope="col" className="text-start">
                            Day
                        </th>
                        <th scope="col">Players</th>
                        <th scope="col">Most at once</th>
                        <th scope="col">Sign-ins</th>
                        <th scope="col">Lobbies opened</th>
                        <th scope="col">New accounts</th>
                    </tr>
                </thead>
                <tbody>
                    {days.map((day) => (
                        <tr key={day.day}>
                            <th scope="row" className="text-start fw-normal text-nowrap">
                                {day.day}
                            </th>
                            <td>{day.players}</td>
                            <td>{day.peakPlayers}</td>
                            <td>{day.signIns}</td>
                            <td>{day.lobbies}</td>
                            <td>{day.newAccounts}</td>
                        </tr>
                    ))}
                </tbody>
            </Table>
            <p className="small text-secondary">
                Totals only, without names. Days follow the server&apos;s clock; counting began when this page was
                added.
            </p>
        </Layout>
    );
}
